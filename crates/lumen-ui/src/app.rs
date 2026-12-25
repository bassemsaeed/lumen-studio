use crate::state::{AppState, CanvasTool, ScopeMode, TimelineTool, Workspace};
use crate::{command_palette, panels, theme, timeline, viewport};
use egui::{Color32, CornerRadius, Key, Margin, Stroke};
use lumen_model::{EvalContext, PreviewScale, TimeUs, TimelineMarker};
use lumen_render::{Compositor, RenderContext, VideoScopes};
use std::path::PathBuf;
use std::sync::Arc;

pub struct LumenApp {
    pub state: AppState,
    last_frame_instant: std::time::Instant,
}

impl LumenApp {
    pub fn new(cc: &eframe::CreationContext<'_>, project: lumen_model::Project, project_path: Option<PathBuf>) -> Self {
        theme::apply_lumen_theme(&cc.egui_ctx);
        let caps = lumen_media::HardwareCaps::probe();
        let mut state = AppState::new(project, project_path, caps);

        // Reuse eframe's wgpu device & queue so rendering runs on the exact same GPU context!
        if let Some(ref rs) = cc.wgpu_render_state {
            let ctx = RenderContext::from_shared(
                Arc::new(rs.device.clone()),
                Arc::new(rs.queue.clone()),
                rs.adapter.get_info().name,
            );
            let shader_dir = PathBuf::from("assets/shaders");
            state.compositor = Some(Compositor::new(ctx, if shader_dir.exists() { Some(&shader_dir) } else { None }));
        } else if let Ok(ctx) = RenderContext::new_headless() {
            state.compositor = Some(Compositor::new(ctx, None));
        }

        // Seed a tasteful sample title if opening a brand-new empty project so the canvas immediately shines!
        if state.project.active_timeline().tracks.iter().all(|t| t.clips.is_empty()) {
            let tid = state.project.active_timeline().tracks[2].id;
            let clip = lumen_model::Clip::new(
                tid,
                "Welcome Title",
                TimeUs::ZERO,
                TimeUs::from_secs_f64(5.0),
                lumen_model::ClipContent::Text(lumen_model::RichTextClip::preset_editorial_mask_reveal("LUMEN STUDIO")),
            );
            let cid = state.project.active_timeline_mut().add_clip(tid, clip).unwrap();
            state.selected_clips = vec![cid];
            state.playhead = TimeUs::from_millis(900);
        }

        Self {
            state,
            last_frame_instant: std::time::Instant::now(),
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.wants_keyboard_input() {
            return;
        }
        ctx.input(|i| {
            let ctrl = i.modifiers.ctrl || i.modifiers.command;
            let shift = i.modifiers.shift;
            if ctrl && i.key_pressed(Key::K) {
                self.state.command_palette_open = !self.state.command_palette_open;
            }
            if ctrl && i.key_pressed(Key::S) {
                self.state.save_project();
            }
            if ctrl && i.key_pressed(Key::O) {
                self.state.open_project_dialog();
            }
            if ctrl && i.key_pressed(Key::Z) {
                if shift { self.state.redo(); } else { self.state.undo(); }
            }
            if i.key_pressed(Key::Space) {
                let p = !self.state.audio_engine.is_playing();
                self.state.audio_engine.set_shuttle_rate(1.0);
                self.state.audio_engine.seek(self.state.playhead);
                self.state.audio_engine.set_playing(p);
            }
            // J/K/L Shuttle
            if i.key_pressed(Key::L) {
                let cur = self.state.audio_engine.shuttle_rate();
                let next = if !self.state.audio_engine.is_playing() || cur <= 0.0 { 1.0 } else { (cur * 2.0).min(8.0) };
                self.state.audio_engine.set_shuttle_rate(next);
                self.state.audio_engine.set_playing(true);
            }
            if i.key_pressed(Key::K) {
                self.state.audio_engine.set_playing(false);
                self.state.audio_engine.set_shuttle_rate(1.0);
            }
            if i.key_pressed(Key::J) {
                let cur = self.state.audio_engine.shuttle_rate();
                let next = if !self.state.audio_engine.is_playing() || cur >= 0.0 { -1.0 } else { (cur * 2.0).max(-8.0) };
                self.state.audio_engine.set_shuttle_rate(next);
                self.state.audio_engine.set_playing(true);
            }
            if i.key_pressed(Key::ArrowLeft) {
                let step = self.state.project.active_timeline().fps.frame_duration().0 * if shift { 10 } else { 1 };
                self.state.playhead = TimeUs((self.state.playhead.0 - step).max(0));
                self.state.audio_engine.seek(self.state.playhead);
                self.state.dirty_preview = true;
            }
            if i.key_pressed(Key::ArrowRight) {
                let step = self.state.project.active_timeline().fps.frame_duration().0 * if shift { 10 } else { 1 };
                self.state.playhead = TimeUs(self.state.playhead.0 + step);
                self.state.audio_engine.seek(self.state.playhead);
                self.state.dirty_preview = true;
            }
            if i.key_pressed(Key::V) { self.state.timeline_tool = TimelineTool::Select; }
            if i.key_pressed(Key::C) || i.key_pressed(Key::B) { self.state.timeline_tool = TimelineTool::Razor; }
            if i.key_pressed(Key::P) { self.state.canvas_tool = CanvasTool::BezierPen; }
            if i.key_pressed(Key::S) && !ctrl { self.state.split_at_playhead(); }
            if i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace) {
                self.state.delete_selected(shift);
            }
            if i.key_pressed(Key::M) {
                let t = self.state.playhead;
                self.state.project.active_timeline_mut().markers.push(TimelineMarker::manual(t, "Marker"));
            }
            if i.key_pressed(Key::I) { self.state.project.active_timeline_mut().mark_in = Some(self.state.playhead); }
            if i.key_pressed(Key::O) && !ctrl { self.state.project.active_timeline_mut().mark_out = Some(self.state.playhead); }
            if i.key_pressed(Key::Num1) { self.state.workspace = Workspace::Edit; }
            if i.key_pressed(Key::Num2) { self.state.workspace = Workspace::MotionMask; }
            if i.key_pressed(Key::Num3) { self.state.workspace = Workspace::Color; }
            if i.key_pressed(Key::Num4) { self.state.workspace = Workspace::Audio; }
            if i.key_pressed(Key::Num5) { self.state.workspace = Workspace::Export; }
            if i.key_pressed(Key::OpenBracket) { self.state.show_left_drawer = !self.state.show_left_drawer; }
            if i.key_pressed(Key::CloseBracket) { self.state.show_right_drawer = !self.state.show_right_drawer; }
            if i.key_pressed(Key::Tab) { self.state.fullscreen_preview = !self.state.fullscreen_preview; }
        });
    }

    fn update_preview_frame(&mut self, ctx: &egui::Context) {
        if self.state.audio_engine.is_playing() {
            let ph = self.state.audio_engine.playhead();
            let dur = self.state.project.active_timeline().duration();
            if ph >= dur {
                if self.state.loop_playback {
                    self.state.playhead = TimeUs::ZERO;
                    self.state.audio_engine.seek(TimeUs::ZERO);
                } else {
                    self.state.audio_engine.set_playing(false);
                }
            } else {
                self.state.playhead = ph;
            }
            self.state.dirty_preview = true;
            ctx.request_repaint();
        }

        if !self.state.dirty_preview && self.state.last_rendered_time == self.state.playhead {
            return;
        }

        let Some(mut comp) = self.state.compositor.take() else {
            return;
        };
        let tl = self.state.project.active_timeline().clone();
        let scale = self.state.project.preview_scale;
        let rw = (tl.width / scale.divisor()).max(320).min(960);
        let rh = (tl.height / scale.divisor()).max(180).min(540);
        let eval_ctx = EvalContext {
            audio_levels: vec![("Music".to_string(), self.state.audio_engine.meter_snapshot().music_peak[0])],
        };

        if let Ok(rgba) = comp.render_frame_rgba(
            &self.state.project,
            &tl,
            &self.state.decoder,
            self.state.playhead,
            rw,
            rh,
            scale,
            &eval_ctx,
            &self.state.overlays,
        ) {
            let color_img = egui::ColorImage::from_rgba_unmultiplied([rw as usize, rh as usize], &rgba);
            if let Some(ref mut tex) = self.state.preview_texture {
                tex.set(color_img, egui::TextureOptions::LINEAR);
            } else {
                self.state.preview_texture = Some(ctx.load_texture("lumen_preview", color_img, egui::TextureOptions::LINEAR));
            }
            if self.state.workspace == Workspace::Color {
                let sc = VideoScopes::compute(&rgba, rw, rh, 220, 110);
                let sc_rgba = match self.state.scope_mode {
                    ScopeMode::Waveform => &sc.waveform_rgba,
                    ScopeMode::Parade => &sc.parade_rgba,
                    ScopeMode::Histogram => &sc.histogram_rgba,
                    ScopeMode::Vectorscope => &sc.vectorscope_rgba,
                };
                let sc_img = egui::ColorImage::from_rgba_unmultiplied([sc.width as usize, sc.height as usize], sc_rgba);
                if let Some(ref mut stex) = self.state.scope_texture {
                    stex.set(sc_img, egui::TextureOptions::LINEAR);
                } else {
                    self.state.scope_texture = Some(ctx.load_texture("lumen_scopes", sc_img, egui::TextureOptions::LINEAR));
                }
                self.state.last_scopes = Some(sc);
            }
            self.state.last_frame_rgba = Some((rw, rh, rgba));
        }

        self.state.compositor = Some(comp);
        self.state.last_rendered_time = self.state.playhead;
        self.state.dirty_preview = false;
    }

    fn tick_autosave(&mut self) {
        if self.state.dirty_since_save && self.state.autosave_timer.elapsed().as_secs() >= 45 {
            self.state.autosave_timer = std::time::Instant::now();
            if let Some(dir) = dirs::cache_dir().map(|d| d.join("lumen/recovery")) {
                let _ = self.state.project.save_to_file(dir.join("autosave.lumen.json"));
            }
        }
    }

    fn tick_export_job(&mut self) {
        let Some(ref job) = self.state.export_job else {
            return;
        };
        if !job.running {
            return;
        }
        // Run synchronous export cleanly on trigger (small projects finish in seconds).
        let settings = self.state.project.export_settings.clone();
        let res = run_project_export(&mut self.state, &settings);
        if let Some(ref mut j) = self.state.export_job {
            j.running = false;
            match res {
                Ok(msg) => {
                    j.done = true;
                    j.progress = 1.0;
                    j.message = msg;
                }
                Err(e) => {
                    j.error = Some(e.to_string());
                    j.message = "Export failed".to_string();
                }
            }
        }
    }
}

pub fn run_project_export(state: &mut AppState, settings: &lumen_model::ExportSettings) -> anyhow::Result<String> {
    let tl = state.project.active_timeline().clone();
    let (start, dur) = if settings.use_in_out_range {
        let s = tl.mark_in.unwrap_or(TimeUs::ZERO);
        let e = tl.mark_out.unwrap_or_else(|| tl.duration());
        (s, TimeUs((e.0 - s.0).max(100_000)))
    } else {
        (TimeUs::ZERO, tl.duration())
    };
    let mut mixer = lumen_audio::default_mixer(state.audio_engine.assets.clone());
    let pcm = mixer.render_offline_range(&state.project, start, dur);
    let total_frames = ((dur.as_secs_f64() * settings.fps.as_f64()).ceil() as u64).max(1);

    let mut session = match lumen_media::ExportSession::start(settings, &state.hw_caps, &pcm, total_frames) {
        Ok(s) => s,
        Err(e) if e.to_string() == "AUDIO_ONLY_DONE" => return Ok(format!("Exported audio to {}", settings.output_path)),
        Err(e) => return Err(e),
    };

    let Some(mut comp) = state.compositor.take() else {
        return Err(anyhow::anyhow!("no compositor available"));
    };
    let eval_ctx = EvalContext::default();
    let ov = lumen_render::PreviewOverlays::default();

    for i in 0..total_frames {
        let t = start + settings.fps.frame_to_time(i as i64);
        let rgba = comp.render_frame_rgba(
            &state.project,
            &tl,
            &state.decoder,
            t,
            settings.width,
            settings.height,
            PreviewScale::Full,
            &eval_ctx,
            &ov,
        )?;
        session.push_rgba_frame(&rgba)?;
    }
    state.compositor = Some(comp);
    let used_vaapi = session.used_vaapi;
    session.finish()?;
    Ok(format!(
        "Exported {total_frames} frames ({}) to {}",
        if used_vaapi { "VA-API HW" } else { "CPU" },
        settings.output_path
    ))
}

impl eframe::App for LumenApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let _dt = self.last_frame_instant.elapsed();
        self.last_frame_instant = std::time::Instant::now();

        self.handle_shortcuts(ctx);
        self.tick_autosave();
        self.tick_export_job();
        self.update_preview_frame(ctx);

        // Slim <=36px Top Header Bar
        egui::TopBottomPanel::top("top_bar")
            .exact_height(36.0)
            .frame(
                egui::Frame::new()
                    .fill(theme::BG_PANEL)
                    .stroke(Stroke::new(1.0_f32, theme::BORDER))
                    .inner_margin(Margin::symmetric(10, 4)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("◆ LUMEN").strong().size(13.5).color(theme::ACCENT));
                    ui.separator();
                    for ws in Workspace::ALL {
                        if theme::pill_button(ui, ws.label(), self.state.workspace == ws).clicked() {
                            self.state.workspace = ws;
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        theme::badge(
                            ui,
                            self.state.hw_caps.summary_badge(),
                            if self.state.hw_caps.h264_vaapi { theme::GREEN } else { theme::GOLD },
                        );
                        let ram_used = self.state.decoder.cache.used_mib();
                        let ram_max = self.state.decoder.cache.max_mib();
                        ui.label(
                            egui::RichText::new(format!("RAM {ram_used:.0}/{ram_max:.0}M"))
                                .size(10.5)
                                .color(theme::TEXT_MUTED),
                        );
                        if ui.small_button("Ctrl+K").clicked() {
                            self.state.command_palette_open = true;
                        }
                        if ui.small_button("Save").clicked() {
                            self.state.save_project();
                        }
                        if ui.small_button("Open").clicked() {
                            self.state.open_project_dialog();
                        }
                    });
                });
            });

        if self.state.fullscreen_preview {
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(theme::BG_APP))
                .show(ctx, |ui| {
                    viewport::show_viewport(ui, &mut self.state);
                });
        } else {
            match self.state.workspace {
                Workspace::Audio => {
                    egui::CentralPanel::default()
                        .frame(egui::Frame::new().fill(theme::BG_PANEL).inner_margin(Margin::same(12)))
                        .show(ctx, |ui| {
                            panels::show_audio_workspace(ui, &mut self.state);
                        });
                }
                Workspace::Export => {
                    egui::CentralPanel::default()
                        .frame(egui::Frame::new().fill(theme::BG_PANEL).inner_margin(Margin::same(16)))
                        .show(ctx, |ui| {
                            panels::show_export_workspace(ui, &mut self.state);
                        });
                }
                Workspace::Edit | Workspace::MotionMask | Workspace::Color => {
                    // Bottom Multi-Track Timeline / Curve Graph Editor
                    egui::TopBottomPanel::bottom("timeline_panel")
                        .resizable(true)
                        .default_height(250.0)
                        .min_height(150.0)
                        .frame(egui::Frame::new().fill(theme::BG_APP))
                        .show(ctx, |ui| {
                            timeline::show_timeline_panel(ui, &mut self.state);
                        });

                    if self.state.show_left_drawer && self.state.workspace != Workspace::Color {
                        egui::SidePanel::left("left_drawer")
                            .resizable(true)
                            .default_width(250.0)
                            .min_width(180.0)
                            .max_width(360.0)
                            .frame(
                                egui::Frame::new()
                                    .fill(theme::BG_PANEL)
                                    .stroke(Stroke::new(1.0_f32, theme::BORDER))
                                    .inner_margin(Margin::same(8)),
                            )
                            .show(ctx, |ui| {
                                panels::show_left_drawer(ui, &mut self.state);
                            });
                    }

                    if self.state.show_right_drawer {
                        egui::SidePanel::right("right_inspector")
                            .resizable(true)
                            .default_width(275.0)
                            .min_width(210.0)
                            .max_width(380.0)
                            .frame(
                                egui::Frame::new()
                                    .fill(theme::BG_PANEL)
                                    .stroke(Stroke::new(1.0_f32, theme::BORDER))
                                    .inner_margin(Margin::same(8)),
                            )
                            .show(ctx, |ui| {
                                if self.state.workspace == Workspace::Color {
                                    panels::show_color_panel(ui, &mut self.state);
                                } else {
                                    panels::show_right_inspector(ui, &mut self.state);
                                }
                            });
                    }

                    egui::CentralPanel::default()
                        .frame(egui::Frame::new().fill(theme::BG_APP))
                        .show(ctx, |ui| {
                            viewport::show_viewport(ui, &mut self.state);
                        });
                }
            }
        }

        // Transient status toast badge
        if let Some((msg, at)) = self.state.status_toast.clone() {
            if at.elapsed().as_secs_f32() < 3.5 {
                egui::Area::new(egui::Id::new("status_toast"))
                    .anchor(egui::Align2::RIGHT_BOTTOM, egui::Vec2::new(-16.0, -16.0))
                    .show(ctx, |ui| {
                        egui::Frame::new()
                            .fill(theme::BG_ELEVATED)
                            .stroke(Stroke::new(1.0_f32, theme::ACCENT))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(Margin::symmetric(12, 6))
                            .show(ui, |ui| {
                                ui.label(egui::RichText::new(msg).color(Color32::WHITE).size(12.0));
                            });
                    });
            }
        }

        command_palette::show_command_palette(ctx, &mut self.state);
    }
}
