use anyhow::{anyhow, Result};
use lumen_media::{ExportSession, HardwareCaps, MediaDecoder};
use lumen_model::{EvalContext, PreviewScale, Project, TimeUs};
use lumen_render::{Compositor, PreviewOverlays, RenderContext};
use std::path::PathBuf;

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let args: Vec<String> = std::env::args().collect();

    if args.iter().any(|a| a == "--check-vaapi") {
        let caps = HardwareCaps::probe();
        print!("{}", caps.report());
        return Ok(());
    }

    if let Some(pos) = args.iter().position(|a| a == "--headless-export") {
        let in_path = args.get(pos + 1).ok_or_else(|| anyhow!("missing input project JSON path"))?;
        let out_path = args.get(pos + 2).ok_or_else(|| anyhow!("missing output video path"))?;
        return run_headless_export(PathBuf::from(in_path), PathBuf::from(out_path));
    }

    let mut project_path: Option<PathBuf> = None;
    if let Some(pos) = args.iter().position(|a| a == "--project") {
        if let Some(p) = args.get(pos + 1) {
            project_path = Some(PathBuf::from(p));
        }
    }

    let project = if let Some(ref p) = project_path {
        Project::load_from_file(p)?
    } else {
        Project::default()
    };

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Lumen Studio — Modern Rust Video Editor")
            .with_inner_size([1280.0, 900.0])
            .with_min_inner_size([960.0, 640.0]),
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };

    eframe::run_native(
        "Lumen Studio",
        options,
        Box::new(move |cc| Ok(Box::new(lumen_ui::LumenApp::new(cc, project, project_path)))),
    )
    .map_err(|e| anyhow!("eframe error: {e}"))?;

    Ok(())
}

fn run_headless_export(project_path: PathBuf, output_path: PathBuf) -> Result<()> {
    let mut project = Project::load_from_file(&project_path)?;
    project.export_settings.output_path = output_path.to_string_lossy().into_owned();
    let settings = project.export_settings.clone();

    let caps = HardwareCaps::probe();
    let decoder = MediaDecoder::new(caps.clone(), project.ram_cache_limit_mib);

    // Pre-decode any audio assets referenced by the project.
    let audio_assets = std::sync::Arc::new(parking_lot::RwLock::new(std::collections::HashMap::new()));
    for asset in &project.assets {
        if asset.has_audio {
            if let Ok(pcm) = decoder.decode_audio_48k(&asset.path) {
                audio_assets.write().insert(asset.id, pcm);
            }
        }
    }

    let tl = project.active_timeline().clone();
    let (start, dur) = if settings.use_in_out_range {
        let s = tl.mark_in.unwrap_or(TimeUs::ZERO);
        let e = tl.mark_out.unwrap_or_else(|| tl.duration());
        (s, TimeUs((e.0 - s.0).max(100_000)))
    } else {
        (TimeUs::ZERO, tl.duration())
    };

    let mut mixer = lumen_audio::default_mixer(audio_assets);
    let pcm = mixer.render_offline_range(&project, start, dur);

    let total_frames = ((dur.as_secs_f64() * settings.fps.as_f64()).ceil() as u64).max(1);
    let ctx = RenderContext::new_headless()?;
    println!("Headless renderer: {} (fallback={})", ctx.adapter_name, ctx.is_fallback_adapter);
    let shader_dir = PathBuf::from("assets/shaders");
    let mut comp = Compositor::new(ctx, if shader_dir.exists() { Some(&shader_dir) } else { None });

    let mut session = match ExportSession::start(&settings, &caps, &pcm, total_frames) {
        Ok(s) => s,
        Err(e) if e.to_string() == "AUDIO_ONLY_DONE" => {
            println!("Audio export complete: {}", output_path.display());
            return Ok(());
        }
        Err(e) => return Err(e),
    };

    let eval_ctx = EvalContext::default();
    let overlays = PreviewOverlays::default();
    for i in 0..total_frames {
        let t = start + settings.fps.frame_to_time(i as i64);
        let rgba = comp.render_frame_rgba(
            &project,
            &tl,
            &decoder,
            t,
            settings.width,
            settings.height,
            PreviewScale::Full,
            &eval_ctx,
            &overlays,
        )?;
        session.push_rgba_frame(&rgba)?;
    }

    let used_vaapi = session.used_vaapi;
    session.finish()?;
    println!(
        "Exported {} frames ({}x{} @ {}, {}) -> {}",
        total_frames,
        settings.width,
        settings.height,
        settings.fps,
        if used_vaapi { "VA-API HW" } else { "CPU" },
        output_path.display()
    );
    Ok(())
}
