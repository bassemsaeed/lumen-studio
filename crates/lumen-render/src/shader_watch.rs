use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use parking_lot::RwLock;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Default)]
pub struct CustomShaderCache {
    pub pipelines: HashMap<PathBuf, wgpu::RenderPipeline>,
    pub errors: HashMap<PathBuf, String>,
    dirty: Vec<PathBuf>,
}

/// Live hot-reloadable `.wgsl` custom transition shader compiler & watcher.
/// Uses `device.push_error_scope` so bad user WGSL never panics the editor!
pub struct CustomShaderWatcher {
    pub cache: Arc<RwLock<CustomShaderCache>>,
    _watcher: Option<RecommendedWatcher>,
    bgl: wgpu::BindGroupLayout,
}

impl CustomShaderWatcher {
    pub fn new(bgl: wgpu::BindGroupLayout, watch_dir: Option<&Path>) -> Self {
        let cache = Arc::new(RwLock::new(CustomShaderCache::default()));
        let watcher_cache = cache.clone();
        let watcher = watch_dir.and_then(|dir| {
            if !dir.exists() {
                return None;
            }
            let mut w = notify::recommended_watcher(move |res: Result<Event, notify::Error>| {
                if let Ok(ev) = res {
                    let mut c = watcher_cache.write();
                    for p in ev.paths {
                        if p.extension().and_then(|e| e.to_str()) == Some("wgsl") {
                            c.dirty.push(p);
                        }
                    }
                }
            })
            .ok()?;
            let _ = w.watch(dir, RecursiveMode::NonRecursive);
            Some(w)
        });
        Self {
            cache,
            _watcher: watcher,
            bgl,
        }
    }

    /// Recompile any modified `.wgsl` files and return a compiled pipeline for `path` if valid.
    pub fn get_or_compile(&self, device: &wgpu::Device, path: &Path) -> Option<wgpu::RenderPipeline> {
        let dirty_paths: Vec<PathBuf> = self.cache.write().dirty.drain(..).collect();
        for dp in dirty_paths {
            self.compile_into(device, &dp);
        }
        if !self.cache.read().pipelines.contains_key(path) && !self.cache.read().errors.contains_key(path) {
            self.compile_into(device, path);
        }
        self.cache.read().pipelines.get(path).cloned()
    }

    pub fn last_error(&self, path: &Path) -> Option<String> {
        self.cache.read().errors.get(path).cloned()
    }

    pub fn compile_into(&self, device: &wgpu::Device, path: &Path) {
        let source = match std::fs::read_to_string(path) {
            Ok(s) => s,
            Err(e) => {
                self.cache.write().errors.insert(path.to_path_buf(), format!("read error: {e}"));
                return;
            }
        };

        device.push_error_scope(wgpu::ErrorFilter::Validation);
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("lumen-custom-transition"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("lumen-custom-trans-layout"),
            bind_group_layouts: &[&self.bgl],
            push_constant_ranges: &[],
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("lumen-custom-trans-pipeline"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let err = pollster::block_on(device.pop_error_scope());
        let mut c = self.cache.write();
        if let Some(e) = err {
            c.errors.insert(path.to_path_buf(), format!("{e}"));
        } else {
            c.errors.remove(path);
            c.pipelines.insert(path.to_path_buf(), pipeline);
        }
    }
}
