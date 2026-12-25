use crate::state::{AppState, ExportJobStatus, InspectorTab, LeftTab, ScopeMode};
use crate::theme;
use crate::widgets::{self, Icon};
use egui::{Color32, CornerRadius, Margin, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use lumen_model::{
    AnimProp, AnimatorOrder, AnimatorUnit, AudioBusId, AudioEffectInstance, AudioEffectKind, BlendMode,
    CaptionTrackData, Clip, ClipContent, ColorGrade, ColorWheel, EasingCurve, EffectInstance, EffectKind,
    ExportCodec, FillLayer, MaskBooleanOp, MaskLayer, MaskShape, RichTextClip, TextAnimator, TimeUs,
    TrackKind, TrackMatteMode, Transition, TransitionKind, VectorShapeClip, VectorShapeKind, HSL_BAND_NAMES,
};

fn toggle_kf(prop: &mut AnimProp, local_t: TimeUs) {
    if let Some(pos) = prop.keyframes.iter().position(|k| (k.time.0 - local_t.0).abs() < 25_000) {
        prop.keyframes.remove(pos);
    } else {
        let v = prop.eval(local_t);
        prop.set_keyframe(local_t, v, EasingCurve::EASE_OUT_EXPO);
    }
}

fn has_kf_at(prop: &AnimProp, local_t: TimeUs) -> bool {
    prop.keyframes.iter().any(|k| (k.time.0 - local_t.0).abs() < 25_000)
}

/// Modern Left Drawer with vertical 44px Icon-Tab Rail + Spacious Card Browser.
pub fn show_left_drawer(ui: &mut egui::Ui, state: &mut AppState) {
    let total_h = ui.available_height();
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;

        // Sleek vertical icon-tab rail
        egui::Frame::new()
            .fill(theme::BG_APP)
            .stroke(Stroke::new(1.0_f32, theme::BORDER))
            .inner_margin(Margin::symmetric(4, 6))
            .show(ui, |ui| {
                ui.set_min_height((total_h - 12.0).max(120.0));
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 5.0;
                    for (tab, icon, tip) in [
                        (LeftTab::Media, Icon::Film, "Media Bin"),
                        (LeftTab::TextPresets, Icon::Type, "Motion Text Presets"),
                        (LeftTab::Shapes, Icon::Shapes, "Vector Shapes & Layers"),
                        (LeftTab::Transitions, Icon::Layers, "Creative Transitions"),
                        (LeftTab::Effects, Icon::Sparkles, "GPU Effects Rack"),
                        (LeftTab::Captions, Icon::Captions, "Smart Captions (SRT/VTT)"),
                    ] {
                        if widgets::icon_button(ui, ("lrail", tip), icon, 32.0, state.left_tab == tab, tip).clicked() {
                            state.left_tab = tab;
                        }
                    }
                });
            });

        // Spacious Content Browser Pane
        egui::Frame::new()
            .fill(theme::BG_PANEL)
            .inner_margin(Margin::same(8))
            .show(ui, |ui| {
                ui.set_width((ui.available_width()).max(130.0));
                egui::ScrollArea::vertical().show(ui, |ui| match state.left_tab {
                    LeftTab::Media => {
                        theme::section_header(ui, "Media Bin");
                        if ui.add_sized([ui.available_width(), 28.0], egui::Button::new(egui::RichText::new("+ Import Media").strong().color(Color32::WHITE)).fill(theme::ACCENT)).clicked() {
                            if let Some(files) = rfd::FileDialog::new()
                                .add_filter("Media", &["mp4", "mov", "mkv", "webm", "avi", "wav", "mp3", "flac", "m4a", "png", "jpg", "jpeg", "webp", "svg"])
                                .pick_files()
                            {
                                for f in files {
                                    state.import_media_path(f);
                                }
                            }
                        }
                        ui.add_space(6.0);
                        if state.project.assets.is_empty() {
                            egui::Frame::new()
                                .fill(theme::BG_CARD)
                                .stroke(Stroke::new(1.0_f32, theme::BORDER))
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(Margin::same(10))
                                .show(ui, |ui| {
                                    ui.label(egui::RichText::new("No media yet").strong().color(theme::TEXT_SECONDARY).size(11.5));
                                    ui.label(egui::RichText::new("Import video, audio, images, or SVGs — or try the Text & Shapes tabs on the rail.").color(theme::TEXT_MUTED).size(10.5));
                                });
                        }
                        let assets = state.project.assets.clone();
                        for asset in assets {
                            egui::Frame::new()
                                .fill(theme::BG_CARD)
                                .stroke(Stroke::new(1.0_f32, theme::BORDER))
                                .corner_radius(CornerRadius::same(7))
                                .inner_margin(Margin::same(7))
                                .show(ui, |ui| {
                                    ui.label(egui::RichText::new(&asset.name).strong().size(11.2).color(theme::TEXT_PRIMARY));
                                    ui.label(
                                        egui::RichText::new(format!("{}×{} · {:.1}s · {}", asset.width, asset.height, asset.duration.as_secs_f64(), asset.codec_name))
                                            .size(10.0)
                                            .color(theme::TEXT_MUTED),
                                    );
                                    ui.add_space(3.0);
                                    ui.horizontal(|ui| {
                                        if theme::pill_button(ui, "+ Stack", false).clicked() {
                                            state.add_asset_to_timeline(asset.id);
                                        }
                                        if asset.width >= 3840 && asset.proxy_path.is_none() {
                                            if theme::pill_button(ui, "Proxy", false).clicked() {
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
                            ui.add_space(4.0);
                        }
                    }
                    LeftTab::TextPresets => {
                        theme::section_header(ui, "Motion Text Presets");
                        for (name, preset) in RichTextClip::builtin_presets() {
                            egui::Frame::new()
                                .fill(theme::BG_CARD)
                                .stroke(Stroke::new(1.0_f32, theme::BORDER))
                                .corner_radius(CornerRadius::same(7))
                                .inner_margin(Margin::same(8))
                                .show(ui, |ui| {
                                    ui.label(egui::RichText::new(name).strong().size(11.3).color(theme::TEXT_PRIMARY));
                                    ui.add_space(2.0);
                                    if theme::pill_button(ui, "+ Add to Timeline", false).clicked() {
                                        state.add_text_preset(name, preset.clone());
                                    }
                                });
                            ui.add_space(4.0);
                        }
                    }
                    LeftTab::Shapes => {
                        theme::section_header(ui, "Vector Shapes (Trim Paths)");
                        for (name, kind) in [
                            ("Draw-On Arrow", VectorShapeKind::Arrow { x1: -180.0, y1: 0.0, x2: 180.0, y2: 0.0, head_size: 32.0 }),
                            ("Highlight Circle", VectorShapeKind::Ellipse { rx: 140.0, ry: 90.0 }),
                            ("Callout Box", VectorShapeKind::Rectangle { width: 320.0, height: 180.0, corner_radius: 18.0 }),
                            ("Star Burst", VectorShapeKind::Star { outer_radius: 120.0, inner_radius: 56.0, points: 5 }),
                            ("Underline", VectorShapeKind::Line { x1: -220.0, y1: 0.0, x2: 220.0, y2: 0.0 }),
                        ] {
                            if ui.add_sized([ui.available_width(), 24.0], egui::Button::new(format!("+ {name}"))).clicked() {
                                let mut sc = VectorShapeClip::default();
                                sc.kind = kind;
                                sc.trim_end.set_keyframe(TimeUs::ZERO, 0.0, EasingCurve::EASE_OUT_EXPO);
                                sc.trim_end.set_keyframe(TimeUs::from_millis(800), 100.0, EasingCurve::EASE_OUT_EXPO);
                                state.add_vector_shape(name, sc);
                            }
                        }
                        theme::section_header(ui, "Special Layers");
                        if ui.add_sized([ui.available_width(), 24.0], egui::Button::new("+ Solid Backdrop")).clicked() {
                            let tid = state.project.active_timeline_mut().find_free_track_or_create(TrackKind::Video, state.playhead, TimeUs::from_secs_f64(5.0));
                            let c = Clip::new(tid, "Solid Backdrop", state.playhead, TimeUs::from_secs_f64(5.0), ClipContent::SolidColor { color: lumen_model::ColorRgba::from_u8(20, 26, 40, 255) });
                            state.record_undo("Add Solid");
                            state.project.active_timeline_mut().add_clip(tid, c);
                        }
                        if ui.add_sized([ui.available_width(), 24.0], egui::Button::new("+ Adjustment Layer")).clicked() {
                            let tid = state.project.active_timeline_mut().add_track("Adj Layer", TrackKind::Adjustment);
                            let c = Clip::new(tid, "Adjustment Layer", state.playhead, TimeUs::from_secs_f64(5.0), ClipContent::AdjustmentLayer);
                            state.record_undo("Add Adjustment Layer");
                            state.project.active_timeline_mut().add_clip(tid, c);
                        }
                        if ui.add_sized([ui.available_width(), 24.0], egui::Button::new("+ 2D Camera")).clicked() {
                            let tid = state.project.active_timeline_mut().add_track("Camera 2D", TrackKind::Camera);
                            let c = Clip::new(tid, "Camera 2D", state.playhead, TimeUs::from_secs_f64(6.0), ClipContent::Camera2D);
                            state.record_undo("Add Camera");
                            state.project.active_timeline_mut().add_clip(tid, c);
                        }
                    }
                    LeftTab::Transitions => {
                        theme::section_header(ui, "Creative Transitions");
                        for (name, kind) in TransitionKind::catalog() {
                            if ui.add_sized([ui.available_width(), 24.0], egui::Button::new(format!("+ {name}"))).clicked() {
                                let tid = state
                                    .primary_selected_clip()
                                    .map(|c| c.track_id)
                                    .unwrap_or_else(|| state.project.active_timeline().tracks[0].id);
                                let from_id = state.selected_clips.first().copied();
                                let tr = Transition::new(tid, from_id, None, state.playhead, TimeUs::from_millis(650), kind);
                                state.record_undo(format!("Add {name}"));
                                state.project.active_timeline_mut().transitions.push(tr);
                                state.toast(format!("Added {name}"));
                            }
                        }
                        theme::section_header(ui, "Custom WGSL Shader");
                        if ui.add_sized([ui.available_width(), 24.0], egui::Button::new("Load .wgsl...")).clicked() {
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
                            ui.label(egui::RichText::new("Select a clip to apply effects").color(theme::TEXT_MUTED).size(10.5));
                        }
                        for (name, kind) in EffectKind::catalog() {
                            if ui.add_sized([ui.available_width(), 23.0], egui::Button::new(format!("+ {name}"))).clicked() {
                                if let Some(clip) = state.primary_selected_clip_mut() {
                                    clip.effects.push(EffectInstance::new(kind));
                                    state.inspector_tab = InspectorTab::Effects;
                                    state.dirty_preview = true;
                                    state.toast(format!("Applied {name}"));
                                }
                            }
                        }
                    }
                    LeftTab::Captions => {
                        theme::section_header(ui, "Smart Captions");
                        if ui.add_sized([ui.available_width(), 26.0], egui::Button::new("Import SRT / VTT...")).clicked() {
                            if let Some(p) = rfd::FileDialog::new().add_filter("Subtitles", &["srt", "vtt"]).pick_file() {
                                if let Ok(text) = std::fs::read_to_string(&p) {
                                    let cues = if p.extension().and_then(|e| e.to_str()) == Some("vtt") {
                                        CaptionTrackData::parse_vtt(&text)
                                    } else {
                                        CaptionTrackData::parse_srt(&text)
                                    };
                                    let n = cues.len();
                                    let dur = state.project.active_timeline().duration().max(TimeUs::from_secs_f64(10.0));
                                    let tid = state.project.active_timeline_mut().find_free_track_or_create(TrackKind::Caption, TimeUs::ZERO, dur);
                                    let mut data = CaptionTrackData::default();
                                    data.cues = cues;
                                    let c = Clip::new(tid, "Captions", TimeUs::ZERO, dur, ClipContent::Captions(data));
                                    state.record_undo("Import Captions");
                                    state.project.active_timeline_mut().add_clip(tid, c);
                                    state.toast(format!("Imported {n} caption cues"));
                                }
                            }
                        }
                        if ui.add_sized([ui.available_width(), 26.0], egui::Button::new("+ Demo Word-Sync")).clicked() {
                            let srt = "1\n00:00:00,200 --> 00:00:02,800\nThis editor runs super fast in Rust\n\n2\n00:00:02,900 --> 00:00:05,500\nBuilt for creators who hate bloat\n";
                            let mut data = CaptionTrackData::default();
                            data.cues = CaptionTrackData::parse_srt(srt);
                            let tid = state.project.active_timeline_mut().find_free_track_or_create(TrackKind::Caption, TimeUs::ZERO, TimeUs::from_secs_f64(6.0));
                            let c = Clip::new(tid, "Captions", TimeUs::ZERO, TimeUs::from_secs_f64(6.0), ClipContent::Captions(data));
                            state.record_undo("Add Demo Captions");
                            state.project.active_timeline_mut().add_clip(tid, c);
                        }
                    }
                });
            });
    });
}

/// Modern 4-Tab Studio Right Inspector (`Basic` · `Content` · `Mask` · `FX`).
pub fn show_right_inspector(ui: &mut egui::Ui, state: &mut AppState) {
    let Some(cid) = state.selected_clips.first().copied() else {
        ui.centered_and_justified(|ui| {
            ui.label(egui::RichText::new("Select a clip to inspect").color(theme::TEXT_MUTED));
        });
        return;
    };

    // Header clip name + 4-tab switcher
    if let Some(clip) = state.project.active_timeline_mut().find_clip_mut(cid) {
        ui.add(egui::TextEdit::singleline(&mut clip.name).desired_width(f32::INFINITY));
    }
    ui.add_space(4.0);
    let mut tab = state.inspector_tab;
    if widgets::segmented_tabs(
        ui,
        "insp_tabs",
        &mut tab,
        &[
            (InspectorTab::Basic, "Basic"),
            (InspectorTab::Content, "Content"),
            (InspectorTab::Mask, "Mask"),
            (InspectorTab::Effects, "FX"),
        ],
    ) {
        state.inspector_tab = tab;
    }
    ui.add_space(6.0);

    let playhead = state.playhead;
    let mut dirty = false;
    let mut replay_clip_start: Option<TimeUs> = None;
    let mut deferred_klt: Option<(uuid::Uuid, usize)> = None;

    egui::ScrollArea::vertical().show(ui, |ui| {
        let Some(clip) = state.project.active_timeline_mut().find_clip_mut(cid) else {
            return;
        };
        let local_t = playhead - clip.start;

        match state.inspector_tab {
            InspectorTab::Basic => {
                widgets::section_card(ui, "card_tf", "Transform & 2.5D", true, |ui| {
                    let kf = has_kf_at(&clip.transform.position_x, local_t);
                    let (c, k) = widgets::scrub_slider(ui, "tf_px", "Pos X", &mut clip.transform.position_x.base, -960.0..=960.0, 0.0, "px", Some(kf));
                    dirty |= c; if k { toggle_kf(&mut clip.transform.position_x, local_t); dirty = true; }

                    let kf = has_kf_at(&clip.transform.position_y, local_t);
                    let (c, k) = widgets::scrub_slider(ui, "tf_py", "Pos Y", &mut clip.transform.position_y.base, -540.0..=540.0, 0.0, "px", Some(kf));
                    dirty |= c; if k { toggle_kf(&mut clip.transform.position_y, local_t); dirty = true; }

                    let kf = has_kf_at(&clip.transform.scale_x, local_t);
                    let (c, k) = widgets::scrub_slider(ui, "tf_sc", "Scale", &mut clip.transform.scale_x.base, 0.05..=4.0, 1.0, "×", Some(kf));
                    dirty |= c; if k { toggle_kf(&mut clip.transform.scale_x, local_t); dirty = true; }

                    let kf = has_kf_at(&clip.transform.rotation_deg, local_t);
                    let (c, k) = widgets::scrub_slider(ui, "tf_rt", "Rotate", &mut clip.transform.rotation_deg.base, -180.0..=180.0, 0.0, "°", Some(kf));
                    dirty |= c; if k { toggle_kf(&mut clip.transform.rotation_deg, local_t); dirty = true; }

                    let (c, _) = widgets::scrub_slider(ui, "tf_tx", "Tilt X", &mut clip.transform.tilt_x_deg.base, -60.0..=60.0, 0.0, "°", None);
                    dirty |= c;
                    let (c, _) = widgets::scrub_slider(ui, "tf_ty", "Tilt Y", &mut clip.transform.tilt_y_deg.base, -60.0..=60.0, 0.0, "°", None);
                    dirty |= c;

                    let kf = has_kf_at(&clip.transform.opacity, local_t);
                    let (c, k) = widgets::scrub_slider(ui, "tf_op", "Opacity", &mut clip.transform.opacity.base, 0.0..=1.0, 1.0, "", Some(kf));
                    dirty |= c; if k { toggle_kf(&mut clip.transform.opacity, local_t); dirty = true; }

                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Blend").size(11.0).color(theme::TEXT_SECONDARY));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            egui::ComboBox::from_id_salt("blend_dd")
                                .width(135.0)
                                .selected_text(clip.transform.blend_mode.label())
                                .show_ui(ui, |ui| {
                                    for bm in BlendMode::ALL {
                                        if ui.selectable_label(clip.transform.blend_mode == bm, bm.label()).clicked() {
                                            clip.transform.blend_mode = bm;
                                            dirty = true;
                                        }
                                    }
                                });
                        });
                    });
                    dirty |= widgets::toggle_switch(ui, ui.id().with("mb_sw"), "Motion Blur", &mut clip.transform.motion_blur_enabled);
                });

                widgets::section_card(ui, "card_yt", "Graphic Card Styling", false, |ui| {
                    dirty |= widgets::toggle_switch(ui, ui.id().with("card_sw"), "Enable Card", &mut clip.card.enabled);
                    if clip.card.enabled {
                        dirty |= widgets::scrub_slider(ui, "cl", "Crop L", &mut clip.card.crop_left.base, 0.0..=0.45, 0.0, "", None).0;
                        dirty |= widgets::scrub_slider(ui, "cr", "Crop R", &mut clip.card.crop_right.base, 0.0..=0.45, 0.0, "", None).0;
                        dirty |= widgets::scrub_slider(ui, "ct", "Crop T", &mut clip.card.crop_top.base, 0.0..=0.45, 0.0, "", None).0;
                        dirty |= widgets::scrub_slider(ui, "cb", "Crop B", &mut clip.card.crop_bottom.base, 0.0..=0.45, 0.0, "", None).0;
                        let mut r_all = clip.card.corner_radii[0];
                        if widgets::scrub_slider(ui, "crad", "Corners", &mut r_all, 0.0..=120.0, 0.0, "px", None).0 {
                            clip.card.corner_radii = [r_all; 4];
                            dirty = true;
                        }
                        dirty |= widgets::scrub_slider(ui, "cbw", "Border", &mut clip.card.border_width, 0.0..=24.0, 0.0, "px", None).0;
                        dirty |= widgets::toggle_switch(ui, ui.id().with("sh_sw"), "Drop Shadow", &mut clip.card.shadow_enabled);
                        if clip.card.shadow_enabled {
                            dirty |= widgets::scrub_slider(ui, "shb", "Blur", &mut clip.card.shadow_blur, 0.0..=80.0, 24.0, "px", None).0;
                            dirty |= widgets::scrub_slider(ui, "shy", "Offset Y", &mut clip.card.shadow_offset_y, -40.0..=60.0, 12.0, "px", None).0;
                        }
                    }
                });

                widgets::section_card(ui, "card_time", "Speed & Reverse", false, |ui| {
                    dirty |= widgets::scrub_slider(ui, "spd", "Speed", &mut clip.time_remap.speed, 0.1..=8.0, 1.0, "×", None).0;
                    dirty |= widgets::toggle_switch(ui, ui.id().with("rev_sw"), "Reverse Playback", &mut clip.time_remap.reverse);
                });
            }

            InspectorTab::Content => {
                match &mut clip.content {
                    ClipContent::Text(tc) => {
                        widgets::section_card(ui, "card_txt", "Typography", true, |ui| {
                            dirty |= ui.add(egui::TextEdit::multiline(&mut tc.text).desired_rows(2).desired_width(f32::INFINITY)).changed();
                            dirty |= widgets::scrub_slider(ui, "tsz", "Size", &mut tc.font_size, 12.0..=220.0, 84.0, "px", None).0;
                            let mut fw = tc.font_weight as f32;
                            if widgets::scrub_slider(ui, "twg", "Weight", &mut fw, 100.0..=900.0, 700.0, "", None).0 {
                                tc.font_weight = fw.round() as u16;
                                dirty = true;
                            }
                            dirty |= widgets::scrub_slider(ui, "ttr", "Tracking", &mut tc.tracking, -10.0..=30.0, 0.0, "", None).0;
                            dirty |= widgets::scrub_slider(ui, "tld", "Leading", &mut tc.leading, 0.8..=2.2, 1.15, "", None).0;
                            ui.horizontal(|ui| {
                                if let Some(FillLayer::Solid { color, .. }) = tc.fills.first_mut() {
                                    let mut ec = theme::to_egui_color(*color);
                                    if ui.color_edit_button_srgba(&mut ec).changed() {
                                        *color = theme::from_egui_color(ec);
                                        dirty = true;
                                    }
                                    ui.label(egui::RichText::new("Fill").size(11.0).color(theme::TEXT_SECONDARY));
                                }
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if theme::pill_button(ui, "Italic", tc.italic).clicked() {
                                        tc.italic = !tc.italic;
                                        dirty = true;
                                    }
                                });
                            });
                            dirty |= widgets::toggle_switch(ui, ui.id().with("pill_sw"), "Pill / Highlighter", &mut tc.pill.enabled);
                            dirty |= widgets::toggle_switch(ui, ui.id().with("path_sw"), "Text on Path", &mut tc.text_on_path.enabled);
                        });

                        widgets::section_card(ui, "card_anim", "Text Animation", true, |ui| {
                            if ui.add_sized([ui.available_width(), 26.0], egui::Button::new(egui::RichText::new("▶ Replay Animation").strong().color(Color32::WHITE)).fill(theme::ACCENT)).clicked() {
                                replay_clip_start = Some(clip.start);
                            }
                            ui.add_space(4.0);
                            // 1-click preset switcher
                            ui.horizontal_wrapped(|ui| {
                                for (name, mut preset) in RichTextClip::builtin_presets() {
                                    let short = match name {
                                        "Editorial Mask Reveal" => "Editorial",
                                        "Kinetic Word-Punch" => "Word-Punch",
                                        "Highlighter Pen Sweep" => "Highlight",
                                        "Odometer Counter" => "Odometer",
                                        "Typewriter" => "Typewriter",
                                        _ => "Lower-3rd",
                                    };
                                    if ui.small_button(short).clicked() {
                                        preset.text = tc.text.clone();
                                        *tc = preset;
                                        dirty = true;
                                        replay_clip_start = Some(clip.start);
                                    }
                                }
                            });
                            if tc.animators.is_empty() {
                                if ui.small_button("+ Add Motion Animator").clicked() {
                                    tc.animators.push(TextAnimator::default());
                                    dirty = true;
                                }
                            } else {
                                let a = &mut tc.animators[0];
                                dirty |= widgets::toggle_switch(ui, ui.id().with("anim_en"), "Enabled", &mut a.enabled);
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new("Unit").size(10.8).color(theme::TEXT_SECONDARY));
                                    for (u, lbl) in [(AnimatorUnit::Character, "Char"), (AnimatorUnit::Word, "Word"), (AnimatorUnit::Line, "Line")] {
                                        if theme::pill_button(ui, lbl, a.unit == u).clicked() { a.unit = u; dirty = true; }
                                    }
                                });
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new("Order").size(10.8).color(theme::TEXT_SECONDARY));
                                    for (o, lbl) in [(AnimatorOrder::Forward, "Fwd"), (AnimatorOrder::Reverse, "Rev"), (AnimatorOrder::CenterOut, "Center")] {
                                        if theme::pill_button(ui, lbl, a.order == o).clicked() { a.order = o; dirty = true; }
                                    }
                                });
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new("Ease").size(10.8).color(theme::TEXT_SECONDARY));
                                    if ui.small_button("Expo").clicked() { a.ease = EasingCurve::EASE_OUT_EXPO; dirty = true; }
                                    if ui.small_button("Back").clicked() { a.ease = EasingCurve::EASE_OUT_BACK; dirty = true; }
                                    if ui.small_button("Spring").clicked() { a.ease = EasingCurve::SNAPPY_SPRING; dirty = true; }
                                    if ui.small_button("Lin").clicked() { a.ease = EasingCurve::Linear; dirty = true; }
                                });
                                dirty |= widgets::scrub_slider(ui, "a_ox", "Offset X", &mut a.offset_x, -200.0..=200.0, 0.0, "px", None).0;
                                dirty |= widgets::scrub_slider(ui, "a_oy", "Offset Y", &mut a.offset_y, -200.0..=200.0, 85.0, "px", None).0;
                                dirty |= widgets::scrub_slider(ui, "a_sc", "Start Scale", &mut a.scale_x, 0.2..=2.2, 1.0, "×", None).0;
                                a.scale_y = a.scale_x;
                                dirty |= widgets::scrub_slider(ui, "a_op", "Start Alpha", &mut a.opacity, 0.0..=1.0, 0.0, "", None).0;
                                dirty |= widgets::scrub_slider(ui, "a_st", "Stagger", &mut a.stagger_ms, 0.0..=250.0, 60.0, "ms", None).0;
                                dirty |= widgets::toggle_switch(ui, ui.id().with("a_clip"), "Mask to Line Box", &mut a.clip_to_line_box);
                            }
                        });
                    }
                    ClipContent::Shape(sc) => {
                        widgets::section_card(ui, "card_vec", "Vector & Trim Paths", true, |ui| {
                            dirty |= widgets::scrub_slider(ui, "vs_w", "Stroke", &mut sc.stroke_width.base, 1.0..=40.0, 10.0, "px", None).0;
                            dirty |= widgets::scrub_slider(ui, "vs_ts", "Trim Start", &mut sc.trim_start.base, 0.0..=100.0, 0.0, "%", None).0;
                            dirty |= widgets::scrub_slider(ui, "vs_te", "Trim End", &mut sc.trim_end.base, 0.0..=100.0, 100.0, "%", None).0;
                            dirty |= widgets::scrub_slider(ui, "vs_to", "Offset", &mut sc.trim_offset.base, 0.0..=100.0, 0.0, "%", None).0;
                            dirty |= widgets::toggle_switch(ui, ui.id().with("vs_fill"), "Fill Shape", &mut sc.fill_enabled);
                        });
                    }
                    _ => {
                        widgets::section_card(ui, "card_nocont", "Clip Content", true, |ui| {
                            ui.label(egui::RichText::new("Media/layer clip — adjust transform in Basic, masks in Mask, or grading/FX in FX & Color.").color(theme::TEXT_MUTED).size(11.0));
                        });
                    }
                }
            }

            InspectorTab::Mask => {
                widgets::section_card(ui, "card_msk", "Masks & Booleans", true, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if ui.small_button("+ Rect").clicked() { clip.masks.layers.push(MaskLayer::new("Rect", MaskShape::default_rect())); dirty = true; }
                        if ui.small_button("+ Ellipse").clicked() { clip.masks.layers.push(MaskLayer::new("Ellipse", MaskShape::default_ellipse())); dirty = true; }
                        if ui.small_button("+ Star").clicked() { clip.masks.layers.push(MaskLayer::new("Star", MaskShape::default_star())); dirty = true; }
                        if ui.small_button("+ Split").clicked() { clip.masks.layers.push(MaskLayer::new("Split", MaskShape::default_split())); dirty = true; }
                        if ui.small_button("+ Bezier").clicked() { clip.masks.layers.push(MaskLayer::new("Bezier", MaskShape::default_bezier())); dirty = true; }
                    });
                    let mut remove_m = None;
                    for (i, m) in clip.masks.layers.iter_mut().enumerate() {
                        egui::Frame::new()
                            .fill(theme::BG_APP)
                            .stroke(Stroke::new(1.0_f32, theme::BORDER))
                            .corner_radius(CornerRadius::same(6))
                            .inner_margin(Margin::same(6))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    dirty |= ui.checkbox(&mut m.enabled, &m.name).changed();
                                    dirty |= ui.checkbox(&mut m.inverted, "Inv").changed();
                                    egui::ComboBox::from_id_salt(("mop", i))
                                        .width(66.0)
                                        .selected_text(format!("{:?}", m.op))
                                        .show_ui(ui, |ui| {
                                            for op in [MaskBooleanOp::Add, MaskBooleanOp::Subtract, MaskBooleanOp::Intersect, MaskBooleanOp::Difference] {
                                                if ui.selectable_label(m.op == op, format!("{op:?}")).clicked() { m.op = op; dirty = true; }
                                            }
                                        });
                                    if widgets::icon_button(ui, ("mdel", i), Icon::Trash, 18.0, false, "Delete Mask").clicked() {
                                        remove_m = Some(i);
                                    }
                                });
                                dirty |= widgets::scrub_slider(ui, ("mfx", i), "Feather X", &mut m.feather_x.base, 0.0..=60.0, 0.0, "px", None).0;
                                dirty |= widgets::scrub_slider(ui, ("mfy", i), "Feather Y", &mut m.feather_y.base, 0.0..=60.0, 0.0, "px", None).0;
                                dirty |= widgets::scrub_slider(ui, ("mex", i), "Expand", &mut m.expansion.base, -80.0..=80.0, 0.0, "px", None).0;
                                if !clip.motion_tracks.is_empty() {
                                    let cur_trk = m
                                        .tracker_id
                                        .and_then(|tid| clip.motion_tracks.iter().find(|t| t.id == tid).map(|t| t.name.as_str()))
                                        .unwrap_or("None");
                                    egui::ComboBox::from_id_salt(("mtrk", i))
                                        .width(140.0)
                                        .selected_text(format!("Track: {cur_trk}"))
                                        .show_ui(ui, |ui| {
                                            if ui.selectable_label(m.tracker_id.is_none(), "None").clicked() { m.tracker_id = None; dirty = true; }
                                            for td in &clip.motion_tracks {
                                                if ui.selectable_label(m.tracker_id == Some(td.id), &td.name).clicked() { m.tracker_id = Some(td.id); dirty = true; }
                                            }
                                        });
                                }
                            });
                    }
                    if let Some(ri) = remove_m {
                        clip.masks.layers.remove(ri);
                        dirty = true;
                    }
                });

                widgets::section_card(ui, "card_trk", "Track Matte & KLT Tracker", true, |ui| {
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
                    if !clip.motion_tracks.is_empty() {
                        for (ti, td) in clip.motion_tracks.iter().enumerate() {
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(format!("{} ({} kf)", td.name, td.keyframes.len())).size(11.0).color(theme::GREEN));
                                if ui.small_button("Run KLT").clicked() {
                                    deferred_klt = Some((cid, ti));
                                }
                            });
                        }
                    } else {
                        ui.label(egui::RichText::new("Select the Track tool in the viewport toolbar to place a point tracker.").size(10.5).color(theme::TEXT_MUTED));
                    }
                });
            }

            InspectorTab::Effects => {
                let catalog = EffectKind::catalog();
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_salt("fx_add_dd")
                        .width(175.0)
                        .selected_text(catalog[state.selected_add_fx_idx.min(catalog.len() - 1)].0)
                        .show_ui(ui, |ui| {
                            for (i, (name, _)) in catalog.iter().enumerate() {
                                ui.selectable_value(&mut state.selected_add_fx_idx, i, *name);
                            }
                        });
                    if theme::pill_button(ui, "+ Add", true).clicked() {
                        let kind = catalog[state.selected_add_fx_idx.min(catalog.len() - 1)].1.clone();
                        clip.effects.push(EffectInstance::new(kind));
                        dirty = true;
                    }
                });
                ui.add_space(4.0);

                if clip.effects.is_empty() {
                    ui.label(egui::RichText::new("No effects on this clip yet.").size(11.0).color(theme::TEXT_MUTED));
                }
                let mut remove_idx = None;
                let mut move_fx: Option<(usize, isize)> = None;
                let n_fx = clip.effects.len();

                for (i, fx) in clip.effects.iter_mut().enumerate() {
                    let lbl = fx.label();
                    egui::Frame::new()
                        .fill(theme::BG_CARD)
                        .stroke(Stroke::new(1.0_f32, theme::BORDER))
                        .corner_radius(CornerRadius::same(7))
                        .inner_margin(Margin::same(7))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                dirty |= ui.checkbox(&mut fx.enabled, egui::RichText::new(lbl).strong().size(11.2)).changed();
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if widgets::icon_button(ui, ("fxdel", i), Icon::Trash, 18.0, false, "Remove Effect").clicked() {
                                        remove_idx = Some(i);
                                    }
                                    if i + 1 < n_fx && widgets::icon_button(ui, ("fxdn", i), Icon::Down, 18.0, false, "Move Down").clicked() {
                                        move_fx = Some((i, 1));
                                    }
                                    if i > 0 && widgets::icon_button(ui, ("fxup", i), Icon::Up, 18.0, false, "Move Up").clicked() {
                                        move_fx = Some((i, -1));
                                    }
                                });
                            });
                            if fx.enabled {
                                match &mut fx.kind {
                                    EffectKind::GaussianBlur { radius } => { dirty |= widgets::scrub_slider(ui, ("gb", i), "Radius", &mut radius.base, 0.0..=60.0, 12.0, "px", None).0; }
                                    EffectKind::DirectionalBlur { angle_deg, amount } => {
                                        dirty |= widgets::scrub_slider(ui, ("dba", i), "Angle", &mut angle_deg.base, 0.0..=360.0, 0.0, "°", None).0;
                                        dirty |= widgets::scrub_slider(ui, ("dbm", i), "Amount", &mut amount.base, 0.0..=60.0, 16.0, "px", None).0;
                                    }
                                    EffectKind::RadialBlur { amount, .. } => { dirty |= widgets::scrub_slider(ui, ("rb", i), "Amount", &mut amount.base, 0.0..=1.0, 0.25, "", None).0; }
                                    EffectKind::LensBlur { radius, .. } => { dirty |= widgets::scrub_slider(ui, ("lb", i), "Radius", &mut radius.base, 0.0..=40.0, 10.0, "px", None).0; }
                                    EffectKind::GlowBloom { threshold, intensity, radius, tint } => {
                                        dirty |= widgets::scrub_slider(ui, ("glt", i), "Thresh", threshold, 0.0..=1.0, 0.72, "", None).0;
                                        dirty |= widgets::scrub_slider(ui, ("gli", i), "Intensity", &mut intensity.base, 0.0..=2.0, 0.55, "", None).0;
                                        dirty |= widgets::scrub_slider(ui, ("glr", i), "Radius", radius, 1.0..=40.0, 14.0, "px", None).0;
                                        let mut ec = theme::to_egui_color(*tint);
                                        if ui.color_edit_button_srgba(&mut ec).changed() { *tint = theme::from_egui_color(ec); dirty = true; }
                                    }
                                    EffectKind::Sharpen { amount } => { dirty |= widgets::scrub_slider(ui, ("sh", i), "Amount", &mut amount.base, 0.0..=2.0, 0.4, "", None).0; }
                                    EffectKind::FilmGrain { amount, size, colored } => {
                                        dirty |= widgets::scrub_slider(ui, ("fga", i), "Amount", &mut amount.base, 0.0..=1.0, 0.18, "", None).0;
                                        dirty |= widgets::scrub_slider(ui, ("fgs", i), "Size", size, 0.5..=5.0, 1.2, "", None).0;
                                        dirty |= widgets::toggle_switch(ui, ui.id().with(("fgc", i)), "Color Grain", colored);
                                    }
                                    EffectKind::Halation { threshold, intensity, spread } => {
                                        dirty |= widgets::scrub_slider(ui, ("ht", i), "Thresh", threshold, 0.0..=1.0, 0.75, "", None).0;
                                        dirty |= widgets::scrub_slider(ui, ("hi", i), "Intensity", &mut intensity.base, 0.0..=2.0, 0.45, "", None).0;
                                        dirty |= widgets::scrub_slider(ui, ("hs", i), "Spread", spread, 1.0..=30.0, 10.0, "px", None).0;
                                    }
                                    EffectKind::ChromaticAberration { amount, angle_deg } => {
                                        dirty |= widgets::scrub_slider(ui, ("ca", i), "Amount", &mut amount.base, 0.0..=2.0, 0.35, "", None).0;
                                        dirty |= widgets::scrub_slider(ui, ("caa", i), "Angle", angle_deg, 0.0..=360.0, 0.0, "°", None).0;
                                    }
                                    EffectKind::Vignette { amount, midpoint, feather } => {
                                        dirty |= widgets::scrub_slider(ui, ("va", i), "Amount", &mut amount.base, 0.0..=1.0, 0.45, "", None).0;
                                        dirty |= widgets::scrub_slider(ui, ("vm", i), "Midpoint", midpoint, 0.0..=1.0, 0.55, "", None).0;
                                        dirty |= widgets::scrub_slider(ui, ("vf", i), "Feather", feather, 0.05..=1.0, 0.45, "", None).0;
                                    }
                                    EffectKind::DisplacementMap { amount, frequency, speed } => {
                                        dirty |= widgets::scrub_slider(ui, ("dma", i), "Amount", &mut amount.base, 0.0..=1.0, 0.12, "", None).0;
                                        dirty |= widgets::scrub_slider(ui, ("dmf", i), "Freq", frequency, 1.0..=40.0, 12.0, "", None).0;
                                        dirty |= widgets::scrub_slider(ui, ("dms", i), "Speed", speed, 0.0..=10.0, 1.5, "", None).0;
                                    }
                                    EffectKind::PosterizeTime { fps } => {
                                        dirty |= widgets::scrub_slider(ui, ("pt", i), "FPS", fps, 2.0..=30.0, 12.0, "", None).0;
                                    }
                                    EffectKind::ChromaKey { key_color, tolerance, softness, spill_suppression, edge_choke } => {
                                        let mut ec = theme::to_egui_color(*key_color);
                                        if ui.color_edit_button_srgba(&mut ec).changed() { *key_color = theme::from_egui_color(ec); dirty = true; }
                                        dirty |= widgets::scrub_slider(ui, ("ckt", i), "Tolerance", tolerance, 0.0..=1.0, 0.34, "", None).0;
                                        dirty |= widgets::scrub_slider(ui, ("cks", i), "Softness", softness, 0.0..=0.5, 0.14, "", None).0;
                                        dirty |= widgets::scrub_slider(ui, ("ckp", i), "Spill", spill_suppression, 0.0..=1.0, 0.6, "", None).0;
                                        dirty |= widgets::scrub_slider(ui, ("cke", i), "Choke", edge_choke, -0.5..=0.5, 0.0, "", None).0;
                                    }
                                    EffectKind::LumaKey { threshold, softness, invert } => {
                                        dirty |= widgets::scrub_slider(ui, ("lkt", i), "Thresh", threshold, 0.0..=1.0, 0.12, "", None).0;
                                        dirty |= widgets::scrub_slider(ui, ("lks", i), "Softness", softness, 0.0..=0.5, 0.08, "", None).0;
                                        dirty |= widgets::toggle_switch(ui, ui.id().with(("lki", i)), "Invert", invert);
                                    }
                                    EffectKind::MosaicPixelate { block_size } => { dirty |= widgets::scrub_slider(ui, ("mos", i), "Block", &mut block_size.base, 2.0..=64.0, 16.0, "px", None).0; }
                                    EffectKind::LensDistortion { k1, scale } => {
                                        dirty |= widgets::scrub_slider(ui, ("ldk", i), "Distort", &mut k1.base, -1.0..=1.0, -0.18, "", None).0;
                                        dirty |= widgets::scrub_slider(ui, ("lds", i), "Scale", scale, 0.5..=2.0, 1.0, "×", None).0;
                                    }
                                    EffectKind::EchoTrails { decay, count } => {
                                        dirty |= widgets::scrub_slider(ui, ("ecd", i), "Decay", decay, 0.0..=1.0, 0.65, "", None).0;
                                        let mut c = *count as f32;
                                        if widgets::scrub_slider(ui, ("ecc", i), "Echoes", &mut c, 1.0..=8.0, 4.0, "", None).0 {
                                            *count = c.round() as u8;
                                            dirty = true;
                                        }
                                    }
                                }
                            }
                        });
                    ui.add_space(3.0);
                }
                if let Some(ri) = remove_idx {
                    clip.effects.remove(ri);
                    dirty = true;
                }
                if let Some((i, delta)) = move_fx {
                    let target = (i as isize + delta) as usize;
                    if target < clip.effects.len() {
                        clip.effects.swap(i, target);
                        dirty = true;
                    }
                }
            }
        }
    });

    if let Some(start_t) = replay_clip_start {
        state.playhead = start_t;
        state.audio_engine.seek(start_t);
        state.audio_engine.set_shuttle_rate(1.0);
        state.audio_engine.set_playing(true);
        dirty = true;
    }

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
            ui.image((tex.id(), Vec2::new(ui.available_width().max(180.0), 108.0)));
            ui.add_space(4.0);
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

        widgets::section_card(ui, "col_prim", "Primary Corrections", true, |ui| {
            dirty |= widgets::scrub_slider(ui, "cexp", "Exposure", &mut g.exposure, -3.0..=3.0, 0.0, " EV", None).0;
            dirty |= widgets::scrub_slider(ui, "ccon", "Contrast", &mut g.contrast, -1.0..=1.0, 0.0, "", None).0;
            dirty |= widgets::scrub_slider(ui, "chi", "Highlights", &mut g.highlights, -1.0..=1.0, 0.0, "", None).0;
            dirty |= widgets::scrub_slider(ui, "csh", "Shadows", &mut g.shadows, -1.0..=1.0, 0.0, "", None).0;
            dirty |= widgets::scrub_slider(ui, "cwh", "Whites", &mut g.whites, -1.0..=1.0, 0.0, "", None).0;
            dirty |= widgets::scrub_slider(ui, "cbl", "Blacks", &mut g.blacks, -1.0..=1.0, 0.0, "", None).0;
            dirty |= widgets::scrub_slider(ui, "ctmp", "Temp", &mut g.temperature, -1.0..=1.0, 0.0, "", None).0;
            dirty |= widgets::scrub_slider(ui, "ctnt", "Tint", &mut g.tint, -1.0..=1.0, 0.0, "", None).0;
            dirty |= widgets::scrub_slider(ui, "cvib", "Vibrance", &mut g.vibrance, -1.0..=1.0, 0.0, "", None).0;
            dirty |= widgets::scrub_slider(ui, "csat", "Saturation", &mut g.saturation, 0.0..=2.0, 1.0, "", None).0;
        });

        widgets::section_card(ui, "col_whl", "3-Way Color Wheels", true, |ui| {
            ui.horizontal(|ui| {
                dirty |= draw_color_wheel(ui, "Lift", &mut g.lift);
                dirty |= draw_color_wheel(ui, "Gamma", &mut g.gamma);
                dirty |= draw_color_wheel(ui, "Gain", &mut g.gain);
            });
        });

        widgets::section_card(ui, "col_crv", "RGB & Luma Curves", true, |ui| {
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
        });

        widgets::section_card(ui, "col_hsl", "8-Band HSL & 3D LUT", false, |ui| {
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
            dirty |= widgets::scrub_slider(ui, "hslh", "Hue", &mut band.hue_deg, -180.0..=180.0, 0.0, "°", None).0;
            dirty |= widgets::scrub_slider(ui, "hsls", "Sat", &mut band.sat, -1.0..=1.0, 0.0, "", None).0;
            dirty |= widgets::scrub_slider(ui, "hsll", "Lum", &mut band.lum, -1.0..=1.0, 0.0, "", None).0;
            ui.add_space(4.0);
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
                dirty |= widgets::scrub_slider(ui, "lutmix", "LUT Mix", &mut g.lut_intensity, 0.0..=1.0, 1.0, "", None).0;
            }
        });
    });

    if dirty {
        state.dirty_preview = true;
        state.dirty_since_save = true;
    }
}

fn draw_color_wheel(ui: &mut egui::Ui, label: &str, wheel: &mut ColorWheel) -> bool {
    let mut changed = false;
    ui.vertical(|ui| {
        let size = 66.0;
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click_and_drag());
        let center = rect.center();
        let rad = size * 0.44;
        ui.painter().circle_filled(center, rad, theme::BG_APP);
        for i in 0..24 {
            let a = (i as f32 / 24.0) * std::f32::consts::TAU;
            let hue = i as f32 / 24.0;
            let col = hsv_to_color32(hue, 0.78, 0.92);
            let p = Pos2::new(center.x + a.cos() * rad * 0.85, center.y + a.sin() * rad * 0.85);
            ui.painter().circle_filled(p, 5.2, col);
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
        ui.label(egui::RichText::new(label).size(10.0).color(theme::TEXT_SECONDARY));
    });
    changed
}

fn draw_curve_editor(ui: &mut egui::Ui, curve: &mut lumen_model::CurveChannel, color: Color32) -> bool {
    let mut changed = false;
    let width = ui.available_width().clamp(160.0, 260.0);
    let size = Vec2::new(width, 128.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
    ui.painter().rect_filled(rect, CornerRadius::same(6), theme::BG_APP);
    ui.painter().rect_stroke(rect, CornerRadius::same(6), Stroke::new(1.0_f32, theme::BORDER), StrokeKind::Inside);

    for i in 1..4 {
        let f = i as f32 / 4.0;
        let x = rect.left() + rect.width() * f;
        let y = rect.top() + rect.height() * f;
        ui.painter().line_segment([Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())], Stroke::new(1.0_f32, theme::BORDER.linear_multiply(0.45)));
        ui.painter().line_segment([Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)], Stroke::new(1.0_f32, theme::BORDER.linear_multiply(0.45)));
    }
    ui.painter().line_segment([rect.left_bottom(), rect.right_top()], Stroke::new(1.0_f32, theme::TEXT_MUTED.linear_multiply(0.25)));

    let to_pos = |x: f32, y: f32| Pos2::new(rect.left() + x * rect.width(), rect.bottom() - y * rect.height());
    let from_pos = |p: Pos2| (
        ((p.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0),
        ((rect.bottom() - p.y) / rect.height().max(1.0)).clamp(0.0, 1.0),
    );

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
                    if idx != 0 && idx + 1 != curve.points.len() {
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

    let pts: Vec<Pos2> = (0..=48).map(|i| { let x = i as f32 / 48.0; to_pos(x, curve.sample(x)) }).collect();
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
        theme::badge(ui, &format!("Integrated: {:.1} LUFS (-14 Target)", meters.master_integrated_lufs), theme::GREEN);
        if meters.music_duck_db < -0.5 {
            theme::badge(ui, &format!("Ducking: {:.1} dB", meters.music_duck_db), theme::GOLD);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if theme::pill_button(ui, "Detect Silences", false).clicked() { state.run_silence_detection(); }
            if theme::pill_button(ui, "Detect Beats", false).clicked() { state.run_beat_detection(); }
        });
    });
    ui.add_space(6.0);

    let spec_rect = Rect::from_min_size(ui.cursor().min, Vec2::new(ui.available_width().max(200.0), 86.0));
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
                .fill(theme::BG_CARD)
                .stroke(Stroke::new(1.0_f32, if state.selected_audio_bus == bus_id { theme::ACCENT } else { theme::BORDER }))
                .corner_radius(CornerRadius::same(9))
                .inner_margin(Margin::same(11))
                .show(ui, |ui| {
                    ui.set_width(220.0);
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(bus_id.label()).strong().color(theme::TEXT_PRIMARY));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if theme::pill_button(ui, "M", cfg.muted).clicked() { cfg.muted = !cfg.muted; }
                            if theme::pill_button(ui, "S", cfg.solo).clicked() { cfg.solo = !cfg.solo; }
                        });
                    });
                    widgets::scrub_slider(ui, ("bg", bus_id), "Gain", &mut cfg.gain_db, -36.0..=12.0, 0.0, "dB", None);
                    widgets::scrub_slider(ui, ("bp", bus_id), "Pan", &mut cfg.pan, -1.0..=1.0, 0.0, "", None);

                    let vu_rect = Rect::from_min_size(ui.cursor().min, Vec2::new(200.0, 12.0));
                    ui.allocate_exact_size(vu_rect.size(), Sense::hover());
                    ui.painter().rect_filled(vu_rect, CornerRadius::same(4), theme::BG_APP);
                    let lvl = peak[0].max(peak[1]).clamp(0.0, 1.0);
                    let fill_r = Rect::from_min_size(vu_rect.min, Vec2::new(vu_rect.width() * lvl, vu_rect.height()));
                    ui.painter().rect_filled(fill_r, CornerRadius::same(4), if lvl > 0.9 { theme::RED } else { theme::GREEN });

                    if bus_id == AudioBusId::Music {
                        ui.add_space(4.0);
                        widgets::toggle_switch(ui, ui.id().with("duck_sw"), "Auto-Duck (Dialogue)", &mut cfg.ducking.enabled);
                        if cfg.ducking.enabled {
                            widgets::scrub_slider(ui, "duck_amt", "Duck", &mut cfg.ducking.duck_amount_db, -24.0..=-2.0, -10.0, "dB", None);
                        }
                    }

                    ui.separator();
                    ui.label(egui::RichText::new(format!("FX Chain ({})", cfg.effects.len())).size(10.5).color(theme::TEXT_MUTED));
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
    ui.add_space(6.0);

    egui::Frame::new()
        .fill(theme::BG_CARD)
        .stroke(Stroke::new(1.0_f32, theme::BORDER))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(16))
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
            ui.add_space(8.0);
            let s = &mut state.project.export_settings;
            ui.horizontal_wrapped(|ui| {
                if theme::pill_button(ui, "YouTube 1080p", s.width == 1920 && s.height == 1080).clicked() { s.width = 1920; s.height = 1080; s.codec = ExportCodec::H264Mp4; }
                if theme::pill_button(ui, "YouTube 4K HEVC", s.width == 3840).clicked() { s.width = 3840; s.height = 2160; s.codec = ExportCodec::HevcMp4; }
                if theme::pill_button(ui, "Shorts 9:16", s.width == 1080 && s.height == 1920).clicked() { s.width = 1080; s.height = 1920; s.codec = ExportCodec::H264Mp4; }
                if theme::pill_button(ui, "WebM Alpha", s.codec == ExportCodec::Vp9WebmAlpha).clicked() { s.codec = ExportCodec::Vp9WebmAlpha; }
                if theme::pill_button(ui, "ProRes 4444", s.codec == ExportCodec::ProRes4444Mov).clicked() { s.codec = ExportCodec::ProRes4444Mov; }
                if theme::pill_button(ui, "WAV Audio", s.codec == ExportCodec::AudioWav).clicked() { s.codec = ExportCodec::AudioWav; }
            });
            ui.add_space(8.0);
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
            let mut qp = s.crf_or_qp as f32;
            if widgets::scrub_slider(ui, "exp_qp", "Quality", &mut qp, 10.0..=35.0, 20.0, " QP", None).0 {
                s.crf_or_qp = qp.round() as u8;
            }
            widgets::toggle_switch(ui, ui.id().with("exp_vaapi"), "Intel VA-API Hardware Encode", &mut s.prefer_vaapi);
            widgets::toggle_switch(ui, ui.id().with("exp_io"), "Export In/Out Mark Range Only", &mut s.use_in_out_range);
            ui.add_space(12.0);

            if ui.add_sized([220.0, 36.0], egui::Button::new(egui::RichText::new("Start Export").strong().color(Color32::WHITE)).fill(theme::ACCENT).corner_radius(CornerRadius::same(7))).clicked() {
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
            .fill(theme::BG_CARD)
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
