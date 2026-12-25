use crate::state::{AppState, ExportJobStatus, LeftTab, ScopeMode};
use crate::theme;
use egui::{Color32, CornerRadius, Margin, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use lumen_model::{
    AudioBusId, AudioEffectInstance, AudioEffectKind, BlendMode, CaptionTrackData, Clip, ClipContent,
    ColorGrade, ColorWheel, EffectInstance, EffectKind, ExportCodec, FillLayer, MaskBooleanOp, MaskLayer,
    MaskShape, RichTextClip, TimeUs, TrackKind, TrackMatteMode, Transition, TransitionKind,
    VectorShapeClip, VectorShapeKind, HSL_BAND_NAMES,
};

pub fn show_left_drawer(ui: &mut egui::Ui, state: &mut AppState) {
    // Tab strip
    ui.horizontal_wrapped(|ui| {
        for (tab, label) in [
            (LeftTab::Media, "Media"),
            (LeftTab::TextPresets, "Text"),
            (LeftTab::Shapes, "Shapes"),
            (LeftTab::Transitions, "Trans"),
            (LeftTab::Effects, "FX"),
            (LeftTab::Captions, "SRT"),
        ] {
            if theme::pill_button(ui, label, state.left_tab == tab).clicked() {
                state.left_tab = tab;
            }
        }
    });
    ui.separator();

    egui::ScrollArea::vertical().show(ui, |ui| match state.left_tab {
        LeftTab::Media => {
            if ui.button("+ Import Video / Audio / Image / SVG").clicked() {
                if let Some(files) = rfd::FileDialog::new()
                    .add_filter("Media", &["mp4", "mov", "mkv", "webm", "avi", "wav", "mp3", "flac", "m4a", "png", "jpg", "jpeg", "webp", "svg"])
                    .pick_files()
                {
                    for f in files {
                        state.import_media_path(f);
                    }
                }
            }
            ui.add_space(4.0);
            if state.project.assets.is_empty() {
                ui.label(egui::RichText::new("No media imported yet.").color(theme::TEXT_MUTED).size(11.5));
                ui.label(egui::RichText::new("Tip: Try the Text or Shapes tabs to create motion graphics right away!").color(theme::TEXT_SECONDARY).size(11.0));
            }
            let assets = state.project.assets.clone();
            for asset in assets {
                egui::Frame::new()
                    .fill(theme::BG_SURFACE)
                    .stroke(Stroke::new(1.0_f32, theme::BORDER))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::same(6))
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new(&asset.name).strong().size(11.5).color(theme::TEXT_PRIMARY));
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(format!("{}x{} · {:.1}s · {}", asset.width, asset.height, asset.duration.as_secs_f64(), asset.codec_name))
                                    .size(10.0)
                                    .color(theme::TEXT_MUTED),
                            );
                        });
                        ui.horizontal(|ui| {
                            if ui.small_button("+ Timeline").clicked() {
                                state.add_asset_to_timeline(asset.id);
                            }
                            if asset.width >= 3840 && asset.proxy_path.is_none() {
                                if ui.small_button("Proxy").on_hover_text("Opt-in low-res 720p proxy").clicked() {
                                    if let Some(dir) = dirs::cache_dir().map(|d| d.join("lumen/proxies")) {
                                        match lumen_media::generate_proxy(&asset, dir, 720, &state.hw_caps) {
                                            Ok(p) => {
                                                if let Some(a) = state.project.assets.iter_mut().find(|x| x.id == asset.id) {
                                                    a.proxy_path = Some(p);
                                                }
                                                state.toast("Created 720p proxy");
                                            }
                                            Err(e) => state.toast(format!("Proxy error: {e}")),
                                        }
                                    }
                                }
                            }
                        });
                    });
                ui.add_space(3.0);
            }
        }
        LeftTab::TextPresets => {
            theme::section_header(ui, "Creative Non-Slop Presets");
            for (name, preset) in RichTextClip::builtin_presets() {
                egui::Frame::new()
                    .fill(theme::BG_SURFACE)
                    .stroke(Stroke::new(1.0_f32, theme::BORDER))
                    .corner_radius(CornerRadius::same(7))
                    .inner_margin(Margin::same(8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(name).strong().size(12.0).color(theme::TEXT_PRIMARY));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button("+ Add").clicked() {
                                    state.add_text_preset(name, preset.clone());
                                }
                            });
                        });
                    });
                ui.add_space(3.0);
            }
        }
        LeftTab::Shapes => {
            theme::section_header(ui, "Vector Shapes (Trim Paths)");
            for (name, kind) in [
                ("Draw-On Arrow", VectorShapeKind::Arrow { x1: -180.0, y1: 0.0, x2: 180.0, y2: 0.0, head_size: 32.0 }),
                ("Highlight Circle", VectorShapeKind::Ellipse { rx: 140.0, ry: 90.0 }),
                ("Rounded Callout Box", VectorShapeKind::Rectangle { width: 320.0, height: 180.0, corner_radius: 18.0 }),
                ("Star Burst", VectorShapeKind::Star { outer_radius: 120.0, inner_radius: 56.0, points: 5 }),
                ("Underline Stroke", VectorShapeKind::Line { x1: -220.0, y1: 0.0, x2: 220.0, y2: 0.0 }),
            ] {
                if ui.button(format!("+ {name}")).clicked() {
                    let mut sc = VectorShapeClip::default();
                    sc.kind = kind;
                    sc.trim_end.set_keyframe(TimeUs::ZERO, 0.0, lumen_model::EasingCurve::EASE_OUT_EXPO);
                    sc.trim_end.set_keyframe(TimeUs::from_millis(800), 100.0, lumen_model::EasingCurve::EASE_OUT_EXPO);
                    state.add_vector_shape(name, sc);
                }
            }
            theme::section_header(ui, "Special Layers");
            if ui.button("+ Solid Color Backdrop").clicked() {
                let tid = state.project.active_timeline_mut().tracks[0].id;
                let c = Clip::new(tid, "Solid Backdrop", state.playhead, TimeUs::from_secs_f64(5.0), ClipContent::SolidColor { color: lumen_model::ColorRgba::from_u8(20, 26, 40, 255) });
                state.record_undo("Add Solid");
                state.project.active_timeline_mut().add_clip(tid, c);
            }
            if ui.button("+ Adjustment Layer").clicked() {
                let tid = state.project.active_timeline_mut().add_track("Adj Layer", TrackKind::Adjustment);
                let c = Clip::new(tid, "Adjustment Layer", state.playhead, TimeUs::from_secs_f64(5.0), ClipContent::AdjustmentLayer);
                state.record_undo("Add Adjustment Layer");
                state.project.active_timeline_mut().add_clip(tid, c);
            }
            if ui.button("+ 2D Virtual Camera").clicked() {
                let tid = state.project.active_timeline_mut().add_track("Camera 2D", TrackKind::Camera);
                let c = Clip::new(tid, "Camera 2D", state.playhead, TimeUs::from_secs_f64(6.0), ClipContent::Camera2D);
                state.record_undo("Add Camera");
                state.project.active_timeline_mut().add_clip(tid, c);
            }
        }
        LeftTab::Transitions => {
            theme::section_header(ui, "Creative Transitions");
            for (name, kind) in TransitionKind::catalog() {
                if ui.button(format!("+ {name}")).clicked() {
                    let tid = state.project.active_timeline().tracks[0].id;
                    let from_id = state.selected_clips.first().copied();
                    let tr = Transition::new(tid, from_id, None, state.playhead, TimeUs::from_millis(650), kind);
                    state.record_undo(format!("Add {name}"));
                    state.project.active_timeline_mut().transitions.push(tr);
                    state.toast(format!("Added {name} at playhead"));
                }
            }
            theme::section_header(ui, "Custom WGSL Shader");
            if ui.button("Load .wgsl Transition...").clicked() {
                if let Some(p) = rfd::FileDialog::new().add_filter("WGSL Shader", &["wgsl"]).pick_file() {
                    let tid = state.project.active_timeline().tracks[0].id;
                    let tr = Transition::new(
                        tid,
                        state.selected_clips.first().copied(),
                        None,
                        state.playhead,
                        TimeUs::from_millis(750),
                        TransitionKind::CustomWgsl { shader_path: p, direction: 25.0, intensity: 1.0, softness: 0.4 },
                    );
                    state.project.active_timeline_mut().transitions.push(tr);
                    state.toast("Added hot-reloadable WGSL transition");
                }
            }
        }
        LeftTab::Effects => {
            theme::section_header(ui, "GPU Effects Rack");
            if state.selected_clips.is_empty() {
                ui.label(egui::RichText::new("Select a clip to apply effects").color(theme::TEXT_MUTED).size(11.0));
            }
            for (name, kind) in EffectKind::catalog() {
                if ui.button(format!("+ {name}")).clicked() {
                    if let Some(clip) = state.primary_selected_clip_mut() {
                        clip.effects.push(EffectInstance::new(kind));
                        state.dirty_preview = true;
                        state.toast(format!("Applied {name}"));
                    }
                }
            }
        }
        LeftTab::Captions => {
            theme::section_header(ui, "Smart Captions (.srt / .vtt)");
            if ui.button("Import SRT / VTT...").clicked() {
                if let Some(p) = rfd::FileDialog::new().add_filter("Subtitles", &["srt", "vtt"]).pick_file() {
                    if let Ok(text) = std::fs::read_to_string(&p) {
                        let cues = if p.extension().and_then(|e| e.to_str()) == Some("vtt") {
                            CaptionTrackData::parse_vtt(&text)
                        } else {
                            CaptionTrackData::parse_srt(&text)
                        };
                        let n = cues.len();
                        let tid = state.project.active_timeline_mut().add_track("Captions", TrackKind::Caption);
                        let mut data = CaptionTrackData::default();
                        data.cues = cues;
                        let dur = state.project.active_timeline().duration().max(TimeUs::from_secs_f64(10.0));
                        let c = Clip::new(tid, "Captions", TimeUs::ZERO, dur, ClipContent::Captions(data));
                        state.record_undo("Import Captions");
                        state.project.active_timeline_mut().add_clip(tid, c);
                        state.toast(format!("Imported {n} caption cues"));
                    }
                }
            }
            if ui.button("+ Demo Word-Synced Captions").clicked() {
                let srt = "1\n00:00:00,200 --> 00:00:02,800\nThis editor runs super fast in Rust\n\n2\n00:00:02,900 --> 00:00:05,500\nBuilt for creators who hate bloat\n";
                let mut data = CaptionTrackData::default();
                data.cues = CaptionTrackData::parse_srt(srt);
                let tid = state.project.active_timeline_mut().add_track("Captions", TrackKind::Caption);
                let c = Clip::new(tid, "Captions", TimeUs::ZERO, TimeUs::from_secs_f64(6.0), ClipContent::Captions(data));
                state.record_undo("Add Demo Captions");
                state.project.active_timeline_mut().add_clip(tid, c);
            }
        }
    });
}

pub fn show_right_inspector(ui: &mut egui::Ui, state: &mut AppState) {
    let Some(cid) = state.selected_clips.first().copied() else {
        ui.centered_and_justified(|ui| {
            ui.label(egui::RichText::new("Select a clip to inspect").color(theme::TEXT_MUTED));
        });
        return;
    };

    let mut dirty = false;
    let mut deferred_klt: Option<(uuid::Uuid, usize)> = None;
    egui::ScrollArea::vertical().show(ui, |ui| {
        let Some(clip) = state.project.active_timeline_mut().find_clip_mut(cid) else {
            return;
        };
        ui.horizontal(|ui| {
            ui.text_edit_singleline(&mut clip.name);
        });
        ui.add_space(2.0);

        // 2D + 2.5D Transform
        egui::CollapsingHeader::new("Transform & 2.5D").default_open(true).show(ui, |ui| {
            dirty |= ui.add(egui::Slider::new(&mut clip.transform.position_x.base, -960.0..=960.0).text("Pos X")).changed();
            dirty |= ui.add(egui::Slider::new(&mut clip.transform.position_y.base, -540.0..=540.0).text("Pos Y")).changed();
            dirty |= ui.add(egui::Slider::new(&mut clip.transform.scale_x.base, 0.05..=4.0).text("Scale")).changed();
            dirty |= ui.add(egui::Slider::new(&mut clip.transform.rotation_deg.base, -180.0..=180.0).text("Rotate°")).changed();
            dirty |= ui.add(egui::Slider::new(&mut clip.transform.tilt_x_deg.base, -60.0..=60.0).text("3D Tilt X")).changed();
            dirty |= ui.add(egui::Slider::new(&mut clip.transform.tilt_y_deg.base, -60.0..=60.0).text("3D Tilt Y")).changed();
            dirty |= ui.add(egui::Slider::new(&mut clip.transform.opacity.base, 0.0..=1.0).text("Opacity")).changed();
            egui::ComboBox::from_label("Blend")
                .selected_text(clip.transform.blend_mode.label())
                .show_ui(ui, |ui| {
                    for bm in BlendMode::ALL {
                        if ui.selectable_label(clip.transform.blend_mode == bm, bm.label()).clicked() {
                            clip.transform.blend_mode = bm;
                            dirty = true;
                        }
                    }
                });
            dirty |= ui.checkbox(&mut clip.transform.motion_blur_enabled, "Shutter Motion Blur").changed();
        });

        // Native YouTube Graphic Card Controls
        egui::CollapsingHeader::new("Graphic Card (Crop / Corners / Shadow)").default_open(false).show(ui, |ui| {
            dirty |= ui.checkbox(&mut clip.card.enabled, "Enable Card Styling").changed();
            if clip.card.enabled {
                dirty |= ui.add(egui::Slider::new(&mut clip.card.crop_left.base, 0.0..=0.45).text("Crop L")).changed();
                dirty |= ui.add(egui::Slider::new(&mut clip.card.crop_right.base, 0.0..=0.45).text("Crop R")).changed();
                dirty |= ui.add(egui::Slider::new(&mut clip.card.corner_radii[0], 0.0..=120.0).text("Radius TL")).changed();
                dirty |= ui.add(egui::Slider::new(&mut clip.card.corner_radii[1], 0.0..=120.0).text("Radius TR")).changed();
                dirty |= ui.add(egui::Slider::new(&mut clip.card.border_width, 0.0..=24.0).text("Border px")).changed();
                dirty |= ui.checkbox(&mut clip.card.shadow_enabled, "Soft Drop Shadow").changed();
                if clip.card.shadow_enabled {
                    dirty |= ui.add(egui::Slider::new(&mut clip.card.shadow_blur, 0.0..=80.0).text("Shadow Blur")).changed();
                    dirty |= ui.add(egui::Slider::new(&mut clip.card.shadow_offset_y, -40.0..=60.0).text("Shadow Y")).changed();
                }
            }
        });

        // Rich Text & Animator Controls
        if let ClipContent::Text(ref mut tc) = clip.content {
            egui::CollapsingHeader::new("Typography & Motion Text").default_open(true).show(ui, |ui| {
                dirty |= ui.text_edit_multiline(&mut tc.text).changed();
                dirty |= ui.add(egui::Slider::new(&mut tc.font_size, 12.0..=220.0).text("Size")).changed();
                dirty |= ui.add(egui::Slider::new(&mut tc.font_weight, 100..=900).text("Weight")).changed();
                dirty |= ui.add(egui::Slider::new(&mut tc.tracking, -10.0..=30.0).text("Tracking")).changed();
                dirty |= ui.add(egui::Slider::new(&mut tc.leading, 0.7..=2.2).text("Leading")).changed();
                dirty |= ui.checkbox(&mut tc.italic, "Italic").changed();
                if let Some(FillLayer::Solid { color, .. }) = tc.fills.first_mut() {
                    let mut ec = theme::to_egui_color(*color);
                    if ui.color_edit_button_srgba(&mut ec).changed() {
                        *color = theme::from_egui_color(ec);
                        dirty = true;
                    }
                }
                dirty |= ui.checkbox(&mut tc.pill.enabled, "Auto-Sizing Pill / Highlighter").changed();
                dirty |= ui.checkbox(&mut tc.text_on_path.enabled, "Text on Bezier Path").changed();
                ui.label(egui::RichText::new(format!("Animators: {}", tc.animators.len())).size(11.0).color(theme::TEXT_MUTED));
            });
        }

        // Vector Trim Paths Controls
        if let ClipContent::Shape(ref mut sc) = clip.content {
            egui::CollapsingHeader::new("Vector & Trim Paths").default_open(true).show(ui, |ui| {
                dirty |= ui.add(egui::Slider::new(&mut sc.stroke_width.base, 1.0..=40.0).text("Stroke")).changed();
                dirty |= ui.add(egui::Slider::new(&mut sc.trim_start.base, 0.0..=100.0).text("Trim Start %")).changed();
                dirty |= ui.add(egui::Slider::new(&mut sc.trim_end.base, 0.0..=100.0).text("Trim End %")).changed();
                dirty |= ui.add(egui::Slider::new(&mut sc.trim_offset.base, 0.0..=100.0).text("Offset %")).changed();
                dirty |= ui.checkbox(&mut sc.fill_enabled, "Fill Shape").changed();
            });
        }

        // Mask Stack & Track Matte
        egui::CollapsingHeader::new("Masks & Track Mattes").default_open(true).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.small_button("+ Rect").clicked() {
                    clip.masks.layers.push(MaskLayer::new("Rect", MaskShape::default_rect()));
                    dirty = true;
                }
                if ui.small_button("+ Ellipse").clicked() {
                    clip.masks.layers.push(MaskLayer::new("Ellipse", MaskShape::default_ellipse()));
                    dirty = true;
                }
                if ui.small_button("+ Star").clicked() {
                    clip.masks.layers.push(MaskLayer::new("Star", MaskShape::default_star()));
                    dirty = true;
                }
                if ui.small_button("+ Split").clicked() {
                    clip.masks.layers.push(MaskLayer::new("Split", MaskShape::default_split()));
                    dirty = true;
                }
                if ui.small_button("+ Pen").clicked() {
                    clip.masks.layers.push(MaskLayer::new("Bezier", MaskShape::default_bezier()));
                    dirty = true;
                }
            });
            for (i, m) in clip.masks.layers.iter_mut().enumerate() {
                ui.group(|ui| {
                    ui.horizontal(|ui| {
                        dirty |= ui.checkbox(&mut m.enabled, &m.name).changed();
                        dirty |= ui.checkbox(&mut m.inverted, "Inv").changed();
                        egui::ComboBox::from_id_salt(("mop", i))
                            .width(72.0)
                            .selected_text(format!("{:?}", m.op))
                            .show_ui(ui, |ui| {
                                for op in [MaskBooleanOp::Add, MaskBooleanOp::Subtract, MaskBooleanOp::Intersect, MaskBooleanOp::Difference] {
                                    if ui.selectable_label(m.op == op, format!("{op:?}")).clicked() {
                                        m.op = op;
                                        dirty = true;
                                    }
                                }
                            });
                    });
                    dirty |= ui.add(egui::Slider::new(&mut m.feather_x.base, 0.0..=60.0).text("Feather X")).changed();
                    dirty |= ui.add(egui::Slider::new(&mut m.feather_y.base, 0.0..=60.0).text("Feather Y")).changed();
                    dirty |= ui.add(egui::Slider::new(&mut m.expansion.base, -80.0..=80.0).text("Expand")).changed();
                    if !clip.motion_tracks.is_empty() {
                        let cur_trk = m
                            .tracker_id
                            .and_then(|tid| clip.motion_tracks.iter().find(|t| t.id == tid).map(|t| t.name.as_str()))
                            .unwrap_or("None");
                        egui::ComboBox::from_id_salt(("mtrk", i))
                            .width(120.0)
                            .selected_text(format!("Track: {cur_trk}"))
                            .show_ui(ui, |ui| {
                                if ui.selectable_label(m.tracker_id.is_none(), "None").clicked() {
                                    m.tracker_id = None;
                                    dirty = true;
                                }
                                for td in &clip.motion_tracks {
                                    if ui.selectable_label(m.tracker_id == Some(td.id), &td.name).clicked() {
                                        m.tracker_id = Some(td.id);
                                        dirty = true;
                                    }
                                }
                            });
                    }
                });
            }
            if !clip.motion_tracks.is_empty() {
                ui.add_space(4.0);
                let mut run_track_idx: Option<usize> = None;
                for (ti, td) in clip.motion_tracks.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(format!("{} ({} kf)", td.name, td.keyframes.len())).size(11.0).color(theme::GREEN));
                        if ui.small_button("Run KLT Track").clicked() {
                            run_track_idx = Some(ti);
                        }
                    });
                }
                if let Some(ti) = run_track_idx {
                    deferred_klt = Some((cid, ti));
                }
            }
            egui::ComboBox::from_label("Track Matte")
                .selected_text(format!("{:?}", clip.track_matte.mode))
                .show_ui(ui, |ui| {
                    for mm in [TrackMatteMode::None, TrackMatteMode::Alpha, TrackMatteMode::AlphaInverted, TrackMatteMode::Luma, TrackMatteMode::LumaInverted] {
                        if ui.selectable_label(clip.track_matte.mode == mm, format!("{mm:?}")).clicked() {
                            clip.track_matte.mode = mm;
                            dirty = true;
                        }
                    }
                });
        });

        // Reorderable GPU Effects Rack
        if !clip.effects.is_empty() {
            egui::CollapsingHeader::new(format!("Effects Rack ({})", clip.effects.len())).default_open(true).show(ui, |ui| {
                let mut remove_idx = None;
                for (i, fx) in clip.effects.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        let lbl = fx.label();
                        dirty |= ui.checkbox(&mut fx.enabled, lbl).changed();
                        if ui.small_button("×").clicked() {
                            remove_idx = Some(i);
                        }
                    });
                }
                if let Some(ri) = remove_idx {
                    clip.effects.remove(ri);
                    dirty = true;
                }
            });
        }

        // Speed / Time Remap
        egui::CollapsingHeader::new("Time & Speed").default_open(false).show(ui, |ui| {
            dirty |= ui.add(egui::Slider::new(&mut clip.time_remap.speed, 0.1..=8.0).text("Speed ×")).changed();
            dirty |= ui.checkbox(&mut clip.time_remap.reverse, "Reverse").changed();
        });
    });

    if let Some((tcid, ti)) = deferred_klt {
        let info = state.project.active_timeline().find_clip(tcid).and_then(|c| {
            let ClipContent::Media { asset_id, source_in } = c.content else { return None; };
            let td = c.motion_tracks.get(ti)?;
            Some((asset_id, source_in, c.duration, td.id, td.name.clone(), td.target_point, td.patch_radius_px))
        });
        if let Some((asset_id, source_in, dur, tid, name, target, patch)) = info {
            if let Some(asset) = state.project.find_asset(asset_id).cloned() {
                let dur_s = dur.as_secs_f64().min(4.0);
                let steps = (dur_s * 10.0).ceil().clamp(2.0, 40.0) as usize;
                let mut gray_frames = Vec::with_capacity(steps);
                for s in 0..steps {
                    let lt = TimeUs::from_secs_f64(dur_s * s as f64 / steps.max(1) as f64);
                    if let Ok(frame) = state.decoder.get_frame(&asset, source_in + lt, lumen_model::PreviewScale::Quarter) {
                        gray_frames.push((lt, lumen_media::GrayImage::from_rgba_frame(&frame)));
                    }
                }
                if gray_frames.len() >= 2 {
                    let mut tracked = lumen_media::track_sequence(name, target, patch, &gray_frames);
                    tracked.id = tid;
                    let kf_len = tracked.keyframes.len();
                    if let Some(c) = state.project.active_timeline_mut().find_clip_mut(tcid) {
                        if let Some(slot) = c.motion_tracks.get_mut(ti) {
                            *slot = tracked;
                        }
                    }
                    state.toast(format!("Tracked {kf_len} keyframes (KLT)"));
                    dirty = true;
                }
            }
        }
    }

    if dirty {
        state.dirty_preview = true;
        state.dirty_since_save = true;
    }
}

/// Dedicated Color Grading Workspace panel (3-Way Wheels, RGB/Luma Curves, 8-Band HSL, .cube LUT, Video Scopes).
pub fn show_color_panel(ui: &mut egui::Ui, state: &mut AppState) {
    let Some(cid) = state.selected_clips.first().copied() else {
        ui.label(egui::RichText::new("Select a clip to color grade").color(theme::TEXT_MUTED));
        return;
    };

    let mut dirty = false;
    egui::ScrollArea::vertical().show(ui, |ui| {
        // Video Scopes Display
        if let Some(ref tex) = state.scope_texture {
            ui.horizontal(|ui| {
                for (m, l) in [
                    (ScopeMode::Waveform, "Wave"),
                    (ScopeMode::Parade, "Parade"),
                    (ScopeMode::Histogram, "Hist"),
                    (ScopeMode::Vectorscope, "Vec"),
                ] {
                    if theme::pill_button(ui, l, state.scope_mode == m).clicked() {
                        state.scope_mode = m;
                    }
                }
            });
            ui.image((tex.id(), Vec2::new(ui.available_width().max(180.0), 110.0)));
            ui.separator();
        }

        let Some(clip) = state.project.active_timeline_mut().find_clip_mut(cid) else {
            return;
        };
        let g = &mut clip.color_grade;

        ui.horizontal_wrapped(|ui| {
            if ui.small_button("Reset").clicked() { *g = ColorGrade::default(); dirty = true; }
            if ui.small_button("Teal/Orange").clicked() { *g = ColorGrade::preset_cinematic_teal_orange(); dirty = true; }
            if ui.small_button("Editorial").clicked() { *g = ColorGrade::preset_crisp_editorial(); dirty = true; }
            if ui.small_button("Moody Film").clicked() { *g = ColorGrade::preset_moody_film(); dirty = true; }
        });

        theme::section_header(ui, "Primary Corrections");
        dirty |= ui.add(egui::Slider::new(&mut g.exposure, -3.0..=3.0).text("Exposure")).changed();
        dirty |= ui.add(egui::Slider::new(&mut g.contrast, -1.0..=1.0).text("Contrast")).changed();
        dirty |= ui.add(egui::Slider::new(&mut g.highlights, -1.0..=1.0).text("Highlights")).changed();
        dirty |= ui.add(egui::Slider::new(&mut g.shadows, -1.0..=1.0).text("Shadows")).changed();
        dirty |= ui.add(egui::Slider::new(&mut g.whites, -1.0..=1.0).text("Whites")).changed();
        dirty |= ui.add(egui::Slider::new(&mut g.blacks, -1.0..=1.0).text("Blacks")).changed();
        dirty |= ui.add(egui::Slider::new(&mut g.temperature, -1.0..=1.0).text("Temp")).changed();
        dirty |= ui.add(egui::Slider::new(&mut g.tint, -1.0..=1.0).text("Tint")).changed();
        dirty |= ui.add(egui::Slider::new(&mut g.vibrance, -1.0..=1.0).text("Vibrance")).changed();
        dirty |= ui.add(egui::Slider::new(&mut g.saturation, 0.0..=2.0).text("Saturation")).changed();

        theme::section_header(ui, "3-Way Color Wheels");
        ui.horizontal(|ui| {
            dirty |= draw_color_wheel(ui, "Lift", &mut g.lift);
            dirty |= draw_color_wheel(ui, "Gamma", &mut g.gamma);
            dirty |= draw_color_wheel(ui, "Gain", &mut g.gain);
        });

        theme::section_header(ui, "RGB & Luma Curves");
        ui.horizontal(|ui| {
            for (idx, lbl) in [(0, "Luma"), (1, "R"), (2, "G"), (3, "B")] {
                if theme::pill_button(ui, lbl, state.active_color_curve_tab == idx).clicked() {
                    state.active_color_curve_tab = idx;
                }
            }
            if ui.small_button("Reset").clicked() {
                let ch = match state.active_color_curve_tab {
                    1 => &mut g.curve_red,
                    2 => &mut g.curve_green,
                    3 => &mut g.curve_blue,
                    _ => &mut g.curve_luma,
                };
                *ch = lumen_model::CurveChannel::default();
                dirty = true;
            }
        });
        let (curve_col, curve_ref) = match state.active_color_curve_tab {
            1 => (theme::RED, &mut g.curve_red),
            2 => (theme::GREEN, &mut g.curve_green),
            3 => (theme::ACCENT, &mut g.curve_blue),
            _ => (Color32::WHITE, &mut g.curve_luma),
        };
        dirty |= draw_curve_editor(ui, curve_ref, curve_col);

        theme::section_header(ui, "8-Band HSL Qualifier");
        let band = &mut g.hsl_bands[state.active_hsl_band];
        egui::ComboBox::from_id_salt("hsl_band")
            .selected_text(HSL_BAND_NAMES[state.active_hsl_band])
            .show_ui(ui, |ui| {
                for (i, n) in HSL_BAND_NAMES.iter().enumerate() {
                    if ui.selectable_label(state.active_hsl_band == i, *n).clicked() {
                        state.active_hsl_band = i;
                    }
                }
            });
        dirty |= ui.add(egui::Slider::new(&mut band.hue_deg, -180.0..=180.0).text("Hue")).changed();
        dirty |= ui.add(egui::Slider::new(&mut band.sat, -1.0..=1.0).text("Sat")).changed();
        dirty |= ui.add(egui::Slider::new(&mut band.lum, -1.0..=1.0).text("Lum")).changed();

        theme::section_header(ui, "3D .cube LUT");
        ui.horizontal(|ui| {
            if ui.button("Load .cube LUT...").clicked() {
                if let Some(p) = rfd::FileDialog::new().add_filter("3D LUT", &["cube"]).pick_file() {
                    g.lut_path = Some(p);
                    dirty = true;
                }
            }
            if g.lut_path.is_some() && ui.small_button("Clear").clicked() {
                g.lut_path = None;
                dirty = true;
            }
        });
        if g.lut_path.is_some() {
            dirty |= ui.add(egui::Slider::new(&mut g.lut_intensity, 0.0..=1.0).text("Mix")).changed();
        }
    });

    if dirty {
        state.dirty_preview = true;
        state.dirty_since_save = true;
    }
}

fn draw_color_wheel(ui: &mut egui::Ui, label: &str, wheel: &mut ColorWheel) -> bool {
    let mut changed = false;
    ui.vertical(|ui| {
        let size = 68.0;
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click_and_drag());
        let center = rect.center();
        let rad = size * 0.44;
        // Paint smooth radial hue ring segments.
        ui.painter().circle_filled(center, rad, theme::BG_APP);
        for i in 0..24 {
            let a = (i as f32 / 24.0) * std::f32::consts::TAU;
            let hue = i as f32 / 24.0;
            let col = hsv_to_color32(hue, 0.75, 0.9);
            let p = Pos2::new(center.x + a.cos() * rad * 0.85, center.y + a.sin() * rad * 0.85);
            ui.painter().circle_filled(p, 5.5, col);
        }
        ui.painter().circle_stroke(center, rad, Stroke::new(1.0_f32, theme::BORDER_STRONG));
        if resp.dragged() {
            if let Some(p) = resp.interact_pointer_pos() {
                let d = (p - center) / rad;
                let clamped = if d.length() > 1.0 { d.normalized() } else { d };
                wheel.r = (clamped.x * 0.35).clamp(-0.4, 0.4);
                wheel.b = (-clamped.x * 0.35).clamp(-0.4, 0.4);
                wheel.g = (-clamped.y * 0.25).clamp(-0.4, 0.4);
                changed = true;
            }
        }
        let puck = Pos2::new(center.x + (wheel.r - wheel.b) * rad * 1.4, center.y - wheel.g * rad * 2.0);
        ui.painter().circle_filled(puck, 4.5, Color32::WHITE);
        ui.painter().circle_stroke(puck, 4.5, Stroke::new(1.5_f32, Color32::BLACK));
        ui.label(egui::RichText::new(label).size(10.5).color(theme::TEXT_SECONDARY));
    });
    changed
}

fn draw_curve_editor(ui: &mut egui::Ui, curve: &mut lumen_model::CurveChannel, color: Color32) -> bool {
    let mut changed = false;
    let width = ui.available_width().clamp(160.0, 260.0);
    let size = Vec2::new(width, 130.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
    ui.painter().rect_filled(rect, CornerRadius::same(6), theme::BG_APP);
    ui.painter().rect_stroke(rect, CornerRadius::same(6), Stroke::new(1.0_f32, theme::BORDER), StrokeKind::Inside);

    // Subtle 4x4 grid + identity diagonal
    for i in 1..4 {
        let f = i as f32 / 4.0;
        let x = rect.left() + rect.width() * f;
        let y = rect.top() + rect.height() * f;
        ui.painter().line_segment([Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())], Stroke::new(1.0_f32, theme::BORDER.linear_multiply(0.45)));
        ui.painter().line_segment([Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)], Stroke::new(1.0_f32, theme::BORDER.linear_multiply(0.45)));
    }
    ui.painter().line_segment([rect.left_bottom(), rect.right_top()], Stroke::new(1.0_f32, theme::TEXT_MUTED.linear_multiply(0.25)));

    let to_pos = |x: f32, y: f32| -> Pos2 {
        Pos2::new(rect.left() + x * rect.width(), rect.bottom() - y * rect.height())
    };
    let from_pos = |p: Pos2| -> (f32, f32) {
        (
            ((p.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0),
            ((rect.bottom() - p.y) / rect.height().max(1.0)).clamp(0.0, 1.0),
        )
    };

    if resp.dragged() || resp.clicked() {
        if let Some(p) = resp.interact_pointer_pos() {
            let (nx, ny) = from_pos(p);
            if let Some((idx, _)) = curve
                .points
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| ((a.x - nx).powi(2) + (a.y - ny).powi(2)).partial_cmp(&((b.x - nx).powi(2) + (b.y - ny).powi(2))).unwrap_or(std::cmp::Ordering::Equal))
            {
                let dist = ((curve.points[idx].x - nx).powi(2) + (curve.points[idx].y - ny).powi(2)).sqrt();
                if dist < 0.14 {
                    let is_end = idx == 0 || idx + 1 == curve.points.len();
                    if !is_end {
                        curve.points[idx].x = nx.clamp(0.02, 0.98);
                    }
                    curve.points[idx].y = ny;
                    changed = true;
                } else if resp.clicked() {
                    curve.points.push(lumen_model::CurvePoint { x: nx, y: ny });
                    curve.points.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal));
                    changed = true;
                }
            }
        }
    }

    // Draw sampled curve polyline
    let pts: Vec<Pos2> = (0..=48)
        .map(|i| {
            let x = i as f32 / 48.0;
            to_pos(x, curve.sample(x))
        })
        .collect();
    ui.painter().add(egui::Shape::line(pts, Stroke::new(2.0_f32, color)));

    for pt in &curve.points {
        let p = to_pos(pt.x, pt.y);
        ui.painter().circle_filled(p, 4.0, color);
        ui.painter().circle_stroke(p, 4.0, Stroke::new(1.0_f32, Color32::BLACK));
    }
    changed
}

fn hsv_to_color32(h: f32, s: f32, v: f32) -> Color32 {
    let i = (h * 6.0).floor() as i32;
    let f = h * 6.0 - i as f32;
    let p = v * (1.0 - s);
    let q = v * (1.0 - f * s);
    let t = v * (1.0 - (1.0 - f) * s);
    let (r, g, b) = match i.rem_euclid(6) {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    Color32::from_rgb((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8)
}

/// Dedicated Audio Workspace: Submix Buses, VU + -14 LUFS, Sidechain Auto-Ducking, Live FFT EQ, Beat/Silence Tools.
pub fn show_audio_workspace(ui: &mut egui::Ui, state: &mut AppState) {
    let meters = state.audio_engine.meter_snapshot();
    ui.horizontal(|ui| {
        ui.heading(egui::RichText::new("Audio Mixer & Loudness").color(theme::TEXT_PRIMARY).size(16.0));
        ui.separator();
        theme::badge(ui, &format!("Momentary: {:.1} LUFS", meters.master_momentary_lufs), theme::ACCENT);
        theme::badge(ui, &format!("Integrated: {:.1} LUFS (Target -14)", meters.master_integrated_lufs), theme::GREEN);
        if meters.music_duck_db < -0.5 {
            theme::badge(ui, &format!("Ducking: {:.1} dB", meters.music_duck_db), theme::GOLD);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("Detect Silences").clicked() { state.run_silence_detection(); }
            if ui.button("Detect Beats").clicked() { state.run_beat_detection(); }
        });
    });
    ui.separator();

    // Live FFT Frequency Spectrum visualizer
    let spec_rect = Rect::from_min_size(ui.cursor().min, Vec2::new(ui.available_width().max(200.0), 82.0));
    ui.allocate_exact_size(spec_rect.size(), Sense::hover());
    ui.painter().rect_filled(spec_rect, CornerRadius::same(8), theme::BG_APP);
    ui.painter().rect_stroke(spec_rect, CornerRadius::same(8), Stroke::new(1.0_f32, theme::BORDER), StrokeKind::Inside);
    if !meters.spectrum_bins.is_empty() {
        let bw = spec_rect.width() / meters.spectrum_bins.len() as f32;
        for (i, &val) in meters.spectrum_bins.iter().enumerate() {
            let h = (val.clamp(0.0, 1.0) * (spec_rect.height() - 10.0)).max(2.0);
            let bar = Rect::from_min_size(
                Pos2::new(spec_rect.left() + i as f32 * bw + 1.0, spec_rect.bottom() - 4.0 - h),
                Vec2::new((bw - 2.0).max(1.5), h),
            );
            let col = if val > 0.85 { theme::RED } else if val > 0.65 { theme::GOLD } else { theme::ACCENT };
            ui.painter().rect_filled(bar, CornerRadius::same(2), col);
        }
    }

    ui.add_space(10.0);
    // 4 Submix Bus Strips (Dialogue, Music, SFX, Master)
    ui.horizontal(|ui| {
        for bus_id in AudioBusId::ALL {
            let peak = match bus_id {
                AudioBusId::Dialogue => meters.dialogue_peak,
                AudioBusId::Music => meters.music_peak,
                AudioBusId::Sfx => meters.sfx_peak,
                AudioBusId::Master => meters.master_peak,
            };
            let cfg = state.project.audio_mixer.bus_mut(bus_id);
            egui::Frame::new()
                .fill(theme::BG_SURFACE)
                .stroke(Stroke::new(1.0_f32, if state.selected_audio_bus == bus_id { theme::ACCENT } else { theme::BORDER }))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width(220.0);
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(bus_id.label()).strong().color(theme::TEXT_PRIMARY));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if theme::pill_button(ui, "M", cfg.muted).clicked() { cfg.muted = !cfg.muted; }
                            if theme::pill_button(ui, "S", cfg.solo).clicked() { cfg.solo = !cfg.solo; }
                        });
                    });
                    ui.add(egui::Slider::new(&mut cfg.gain_db, -36.0..=12.0).text("dB"));
                    ui.add(egui::Slider::new(&mut cfg.pan, -1.0..=1.0).text("Pan"));

                    // Mini stereo VU peak bar
                    let vu_rect = Rect::from_min_size(ui.cursor().min, Vec2::new(200.0, 14.0));
                    ui.allocate_exact_size(vu_rect.size(), Sense::hover());
                    ui.painter().rect_filled(vu_rect, CornerRadius::same(3), theme::BG_APP);
                    let lvl = peak[0].max(peak[1]).clamp(0.0, 1.0);
                    let fill_r = Rect::from_min_size(vu_rect.min, Vec2::new(vu_rect.width() * lvl, vu_rect.height()));
                    ui.painter().rect_filled(fill_r, CornerRadius::same(3), if lvl > 0.9 { theme::RED } else { theme::GREEN });

                    if bus_id == AudioBusId::Music {
                        ui.checkbox(&mut cfg.ducking.enabled, "Auto-Duck on Dialogue");
                        if cfg.ducking.enabled {
                            ui.add(egui::Slider::new(&mut cfg.ducking.duck_amount_db, -24.0..=-2.0).text("Duck dB"));
                        }
                    }

                    ui.separator();
                    ui.label(egui::RichText::new(format!("FX Chain ({})", cfg.effects.len())).size(11.0).color(theme::TEXT_MUTED));
                    egui::ComboBox::from_id_salt(("add_afx", bus_id))
                        .selected_text("+ Add Audio FX")
                        .show_ui(ui, |ui| {
                            for (name, kind) in AudioEffectKind::catalog() {
                                if ui.button(name).clicked() {
                                    cfg.effects.push(AudioEffectInstance::new(kind));
                                }
                            }
                        });
                    for fx in &mut cfg.effects {
                        ui.checkbox(&mut fx.enabled, fx.kind.label());
                    }
                });
        }
    });
    if !state.detected_silences.is_empty() {
        ui.add_space(8.0);
        ui.label(egui::RichText::new(format!("Jump-Cut Assistant: {} dead-air silence spans detected.", state.detected_silences.len())).color(theme::GOLD));
    }
}

/// Dedicated Export Workspace (YouTube 1080p/4K VA-API/CPU, Shorts 9:16, WebM Alpha, ProRes, Audio-Only).
pub fn show_export_workspace(ui: &mut egui::Ui, state: &mut AppState) {
    ui.heading(egui::RichText::new("Export & Render Queue").color(theme::TEXT_PRIMARY).size(18.0));
    ui.separator();

    egui::Frame::new()
        .fill(theme::BG_SURFACE)
        .stroke(Stroke::new(1.0_f32, theme::BORDER))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_max_width(640.0);
            ui.horizontal(|ui| {
                ui.label("Hardware Encoder:");
                theme::badge(
                    ui,
                    state.hw_caps.summary_badge(),
                    if state.hw_caps.h264_vaapi { theme::GREEN } else { theme::GOLD },
                );
            });
            ui.add_space(6.0);
            let s = &mut state.project.export_settings;
            ui.horizontal_wrapped(|ui| {
                if ui.button("YouTube 1080p").clicked() { s.width = 1920; s.height = 1080; s.codec = ExportCodec::H264Mp4; }
                if ui.button("YouTube 4K HEVC").clicked() { s.width = 3840; s.height = 2160; s.codec = ExportCodec::HevcMp4; }
                if ui.button("Shorts 9:16").clicked() { s.width = 1080; s.height = 1920; s.codec = ExportCodec::H264Mp4; }
                if ui.button("Transparent WebM").clicked() { s.codec = ExportCodec::Vp9WebmAlpha; }
                if ui.button("ProRes 4444").clicked() { s.codec = ExportCodec::ProRes4444Mov; }
                if ui.button("WAV Audio Only").clicked() { s.codec = ExportCodec::AudioWav; }
            });
            ui.add_space(6.0);
            egui::ComboBox::from_label("Format / Codec")
                .width(260.0)
                .selected_text(s.codec.label())
                .show_ui(ui, |ui| {
                    for c in ExportCodec::ALL {
                        ui.selectable_value(&mut s.codec, c, c.label());
                    }
                });
            ui.horizontal(|ui| {
                ui.label("Output:");
                ui.text_edit_singleline(&mut s.output_path);
                if ui.button("Browse").clicked() {
                    if let Some(p) = rfd::FileDialog::new()
                        .set_file_name(format!("export.{}", s.codec.extension()))
                        .save_file()
                    {
                        s.output_path = p.to_string_lossy().into_owned();
                    }
                }
            });
            ui.add(egui::Slider::new(&mut s.crf_or_qp, 10..=35).text("Quality (CRF/QP)"));
            ui.checkbox(&mut s.prefer_vaapi, "Use Intel VA-API Hardware Encoding (auto-fallback to CPU)");
            ui.checkbox(&mut s.use_in_out_range, "Export In/Out Mark Range Only");
            ui.add_space(10.0);

            if ui.add_sized([200.0, 34.0], egui::Button::new(egui::RichText::new("Start Export").strong().color(Color32::WHITE)).fill(theme::ACCENT)).clicked() {
                state.export_job = Some(ExportJobStatus {
                    output_path: s.output_path.clone(),
                    progress: 0.0,
                    message: "Starting render...".to_string(),
                    running: true,
                    done: false,
                    error: None,
                });
            }
        });

    if let Some(ref job) = state.export_job {
        ui.add_space(12.0);
        egui::Frame::new()
            .fill(theme::BG_SURFACE)
            .stroke(Stroke::new(1.0_f32, theme::BORDER))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::same(12))
            .show(ui, |ui| {
                ui.label(egui::RichText::new(&job.output_path).strong());
                ui.add(egui::ProgressBar::new(job.progress).text(&job.message).animate(job.running));
                if let Some(ref e) = job.error {
                    ui.label(egui::RichText::new(e).color(theme::RED));
                }
            });
    }
}
