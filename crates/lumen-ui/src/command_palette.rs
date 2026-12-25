use crate::state::{AppState, BottomPanelTab, CanvasTool, TimelineTool, Workspace};
use crate::theme;
use egui::{Align2, Key, Margin, Stroke, Vec2};
use lumen_model::{ClipContent, RichTextClip, TimelineMarker, TrackKind};

struct CmdEntry {
    label: &'static str,
    category: &'static str,
    shortcut: &'static str,
    action: fn(&mut AppState),
}

fn command_catalog() -> Vec<CmdEntry> {
    vec![
        CmdEntry { label: "Workspace: Edit", category: "View", shortcut: "1", action: |s| s.workspace = Workspace::Edit },
        CmdEntry { label: "Workspace: Motion & Mask", category: "View", shortcut: "2", action: |s| s.workspace = Workspace::MotionMask },
        CmdEntry { label: "Workspace: Color", category: "View", shortcut: "3", action: |s| s.workspace = Workspace::Color },
        CmdEntry { label: "Workspace: Audio", category: "View", shortcut: "4", action: |s| s.workspace = Workspace::Audio },
        CmdEntry { label: "Workspace: Export", category: "View", shortcut: "5", action: |s| s.workspace = Workspace::Export },
        CmdEntry { label: "Toggle Fullscreen Preview", category: "View", shortcut: "Tab", action: |s| s.fullscreen_preview = !s.fullscreen_preview },
        CmdEntry { label: "Toggle Curve Graph Editor", category: "Motion", shortcut: "", action: |s| {
            s.bottom_tab = if s.bottom_tab == BottomPanelTab::GraphEditor { BottomPanelTab::Timeline } else { BottomPanelTab::GraphEditor };
        }},
        CmdEntry { label: "Split Clip at Playhead", category: "Edit", shortcut: "S", action: |s| s.split_at_playhead() },
        CmdEntry { label: "Ripple Delete Selected", category: "Edit", shortcut: "Shift+Del", action: |s| s.delete_selected(true) },
        CmdEntry { label: "Select Tool", category: "Tool", shortcut: "V", action: |s| s.timeline_tool = TimelineTool::Select },
        CmdEntry { label: "Razor Tool", category: "Tool", shortcut: "C", action: |s| s.timeline_tool = TimelineTool::Razor },
        CmdEntry { label: "Bezier Pen Tool", category: "Mask", shortcut: "P", action: |s| s.canvas_tool = CanvasTool::BezierPen },
        CmdEntry { label: "Transform Gizmo", category: "Mask", shortcut: "", action: |s| s.canvas_tool = CanvasTool::Transform },
        CmdEntry { label: "Add Marker at Playhead", category: "Timeline", shortcut: "M", action: |s| {
            let t = s.playhead;
            s.project.active_timeline_mut().markers.push(TimelineMarker::manual(t, "Marker"));
            s.toast("Marker added");
        }},
        CmdEntry { label: "Add Adjustment Layer", category: "Layer", shortcut: "", action: |s| {
            let tr = s.project.active_timeline_mut().add_track("Adj Layer", TrackKind::Adjustment);
            let c = lumen_model::Clip::new(tr, "Adjustment Layer", s.playhead, lumen_model::TimeUs::from_secs_f64(4.0), ClipContent::AdjustmentLayer);
            s.record_undo("Add Adjustment Layer");
            s.project.active_timeline_mut().add_clip(tr, c);
        }},
        CmdEntry { label: "Add 2D Virtual Camera", category: "Layer", shortcut: "", action: |s| {
            let tr = s.project.active_timeline_mut().add_track("Camera 2D", TrackKind::Camera);
            let c = lumen_model::Clip::new(tr, "Camera 2D", s.playhead, lumen_model::TimeUs::from_secs_f64(6.0), ClipContent::Camera2D);
            s.record_undo("Add Camera");
            s.project.active_timeline_mut().add_clip(tr, c);
        }},
        CmdEntry { label: "Duplicate Timeline as 9:16 Shorts", category: "Timeline", shortcut: "", action: |s| {
            let dup = s.project.active_timeline().duplicate_with_aspect("Shorts 9:16", 1080, 1920);
            s.record_undo("Duplicate 9:16");
            s.project.timelines.push(dup);
            s.project.active_timeline_index = s.project.timelines.len() - 1;
            s.toast("Created 9:16 Shorts sequence");
        }},
        CmdEntry { label: "Add Text: Editorial Mask Reveal", category: "Text", shortcut: "", action: |s| {
            s.add_text_preset("Editorial Mask Reveal", RichTextClip::preset_editorial_mask_reveal("Editorial Motion"));
        }},
        CmdEntry { label: "Add Text: Kinetic Word-Punch", category: "Text", shortcut: "", action: |s| {
            s.add_text_preset("Kinetic Word-Punch", RichTextClip::preset_kinetic_word_punch("MAKE IT POP"));
        }},
        CmdEntry { label: "Add Text: Highlighter Pen Sweep", category: "Text", shortcut: "", action: |s| {
            s.add_text_preset("Highlighter Pen Sweep", RichTextClip::preset_highlighter_sweep("Key Insight"));
        }},
        CmdEntry { label: "Add Text: Odometer Counter", category: "Text", shortcut: "", action: |s| {
            s.add_text_preset("Odometer Counter", RichTextClip::preset_odometer_counter(0.0, 1_000_000.0, "", " views"));
        }},
        CmdEntry { label: "Add Text: Typewriter", category: "Text", shortcut: "", action: |s| {
            s.add_text_preset("Typewriter", RichTextClip::preset_typewriter("cargo build --release"));
        }},
        CmdEntry { label: "Detect Audio Beats & Add Markers", category: "Audio", shortcut: "", action: |s| s.run_beat_detection() },
        CmdEntry { label: "Detect Dead-Air Silences", category: "Audio", shortcut: "", action: |s| s.run_silence_detection() },
        CmdEntry { label: "Toggle A/B Color Compare Wipe", category: "Color", shortcut: "", action: |s| {
            s.overlays.ab_compare_enabled = !s.overlays.ab_compare_enabled;
            s.dirty_preview = true;
        }},
        CmdEntry { label: "Toggle Match-Cut Onion Skin", category: "Edit", shortcut: "", action: |s| {
            s.overlays.onion_skin_enabled = !s.overlays.onion_skin_enabled;
            s.dirty_preview = true;
        }},
        CmdEntry { label: "Save Project", category: "File", shortcut: "Ctrl+S", action: |s| s.save_project() },
        CmdEntry { label: "Open Project", category: "File", shortcut: "Ctrl+O", action: |s| s.open_project_dialog() },
        CmdEntry { label: "Undo", category: "Edit", shortcut: "Ctrl+Z", action: |s| s.undo() },
        CmdEntry { label: "Redo", category: "Edit", shortcut: "Ctrl+Shift+Z", action: |s| s.redo() },
    ]
}

pub fn show_command_palette(ctx: &egui::Context, state: &mut AppState) {
    if !state.command_palette_open {
        return;
    }
    if ctx.input(|i| i.key_pressed(Key::Escape)) {
        state.command_palette_open = false;
        return;
    }

    let mut close = false;
    let mut chosen: Option<fn(&mut AppState)> = None;

    egui::Window::new("command_palette")
        .title_bar(false)
        .resizable(false)
        .collapsible(false)
        .anchor(Align2::CENTER_TOP, Vec2::new(0.0, 90.0))
        .fixed_size(Vec2::new(480.0, 340.0))
        .frame(
            egui::Frame::new()
                .fill(theme::BG_SURFACE)
                .stroke(Stroke::new(1.0_f32, theme::BORDER_STRONG))
                .corner_radius(egui::CornerRadius::same(10))
                .inner_margin(Margin::same(10)),
        )
        .show(ctx, |ui| {
            let te = ui.add(
                egui::TextEdit::singleline(&mut state.command_query)
                    .hint_text("Search commands, presets, workspaces...")
                    .desired_width(f32::INFINITY),
            );
            te.request_focus();
            ui.add_space(6.0);
            ui.separator();

            let q = state.command_query.to_lowercase();
            let catalog = command_catalog();
            let filtered: Vec<&CmdEntry> = catalog
                .iter()
                .filter(|c| {
                    q.is_empty()
                        || c.label.to_lowercase().contains(&q)
                        || c.category.to_lowercase().contains(&q)
                })
                .collect();

            egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                for (i, entry) in filtered.iter().enumerate() {
                    let pressed_enter = i == 0 && ctx.input(|inp| inp.key_pressed(Key::Enter));
                    let resp = ui.horizontal(|ui| {
                        theme::badge(ui, entry.category, theme::ACCENT);
                        let btn = ui.add(
                            egui::Button::new(egui::RichText::new(entry.label).color(theme::TEXT_PRIMARY).size(12.5))
                                .frame(false),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if !entry.shortcut.is_empty() {
                                ui.label(egui::RichText::new(entry.shortcut).color(theme::TEXT_MUTED).size(11.0));
                            }
                        });
                        btn
                    }).inner;
                    if resp.clicked() || pressed_enter {
                        chosen = Some(entry.action);
                        close = true;
                        break;
                    }
                }
            });
        });

    if let Some(act) = chosen {
        act(state);
    }
    if close {
        state.command_palette_open = false;
        state.command_query.clear();
    }
}
