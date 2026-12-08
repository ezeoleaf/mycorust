//! Hyphal trails, drawn incrementally into render targets.
//!
//! A long run keeps hundreds of thousands of live segments, far too many to
//! redraw every frame. Each segment is drawn once instead, into the layer for
//! the time bucket it was born in. The layers are then composited with the
//! fade of their bucket's age, and reused once the bucket has expired.

use macroquad::prelude::*;

use crate::visualization::{species_color, trail_fade, TRAIL_ALPHA_THRESHOLD};
use mycorust_mycelium::simulation::Simulation;

pub const TRAIL_THICKNESS: f32 = 1.5;

/// Above this camera zoom the layers look soft; draw the segments directly.
pub const MAX_LAYER_ZOOM: f32 = 2.0;

/// Buckets one segment lifetime is split into. The fade is quantised to this many steps.
const BUCKETS: u64 = 16;

/// Largest layer texture, in pixels per side.
const MAX_LAYER_PIXELS: f32 = 4096.0;

struct Layer {
    target: RenderTarget,
    camera: Camera2D,
    /// The time bucket whose segments this layer holds.
    bucket: Option<u64>,
}

pub struct TrailLayers {
    layers: Vec<Layer>,
    world_size: f32,
    /// Simulation steps per bucket.
    bucket_frames: u64,
    /// `frame_index` up to which segments have been drawn.
    synced: Option<u64>,
}

impl TrailLayers {
    pub fn new(sim: &Simulation) -> Self {
        let config = &sim.config;
        let world_size = (config.grid_size as f32 * config.cell_size).max(1.0);
        let pixels = world_size.ceil().min(MAX_LAYER_PIXELS) as u32;

        let lifetime_frames = if config.segment_age_increment > 0.0 {
            (config.max_segment_age / config.segment_age_increment).ceil() as u64
        } else {
            u64::MAX // Segments never age
        };
        let bucket_frames = (lifetime_frames / BUCKETS).max(1);

        // A lifetime overlaps one more bucket than it is split into
        let layers = (0..=BUCKETS)
            .map(|_| {
                let target = render_target(pixels, pixels);
                target.texture.set_filter(FilterMode::Linear);
                let mut camera =
                    Camera2D::from_display_rect(Rect::new(0.0, 0.0, world_size, world_size));
                camera.render_target = Some(target.clone());
                Layer {
                    target,
                    camera,
                    bucket: None,
                }
            })
            .collect();

        Self {
            layers,
            world_size,
            bucket_frames,
            synced: None,
        }
    }

    /// Draw the segments laid down since the last call into their layers.
    /// Call before anything else is drawn in the frame; leaves the default camera set.
    pub fn sync(&mut self, sim: &Simulation) {
        let frame = sim.state.frame_index;
        let segments = &sim.state.segments;

        // Reset or cleared trails: start over
        if segments.is_empty() || self.synced.is_some_and(|synced| frame < synced) {
            self.clear();
            self.synced = None;
        }
        let fresh = match self.synced {
            Some(synced) => segments
                .iter()
                .rev()
                .take_while(|s| s.born > synced)
                .count(),
            None => segments.len(),
        };
        self.synced = Some(frame);
        if fresh == 0 {
            return;
        }

        let layer_count = self.layers.len() as u64;
        let mut drawing = None;
        for segment in segments.range(segments.len() - fresh..) {
            let bucket = segment.born / self.bucket_frames;
            let slot = (bucket % layer_count) as usize;
            if drawing != Some(slot) {
                let layer = &mut self.layers[slot];
                set_camera(&layer.camera);
                if layer.bucket != Some(bucket) {
                    // The bucket this layer held has expired
                    clear_background(BLANK);
                    layer.bucket = Some(bucket);
                }
                drawing = Some(slot);
            }
            draw_line(
                segment.from.x,
                segment.from.y,
                segment.to.x,
                segment.to.y,
                TRAIL_THICKNESS,
                species_color(segment.species),
            );
        }
        set_default_camera();
    }

    fn clear(&mut self) {
        let mut cleared = false;
        for layer in self.layers.iter_mut().filter(|l| l.bucket.is_some()) {
            set_camera(&layer.camera);
            clear_background(BLANK);
            layer.bucket = None;
            cleared = true;
        }
        if cleared {
            set_default_camera();
        }
    }

    /// Composite the layers, oldest first so fresh trails end up on top.
    pub fn draw(&self, sim: &Simulation) {
        if !sim.hyphae_visible {
            return;
        }
        let frame = sim.state.frame_index;
        let newest = frame / self.bucket_frames;
        let layer_count = self.layers.len() as u64;

        for bucket in newest.saturating_sub(BUCKETS)..=newest {
            let layer = &self.layers[(bucket % layer_count) as usize];
            if layer.bucket != Some(bucket) {
                continue;
            }
            // Mean age of the bucket's segments; the newest bucket is still filling up
            let elapsed = frame - bucket * self.bucket_frames;
            let mean_age_frames = elapsed - elapsed.min(self.bucket_frames) / 2;
            let age = mean_age_frames as f32 * sim.config.segment_age_increment;

            let fade = trail_fade(age, sim.config.max_segment_age);
            if fade.a < TRAIL_ALPHA_THRESHOLD {
                continue;
            }
            draw_texture_ex(
                &layer.target.texture,
                0.0,
                0.0,
                fade,
                DrawTextureParams {
                    dest_size: Some(vec2(self.world_size, self.world_size)),
                    // Render targets come out upside down
                    flip_y: true,
                    ..Default::default()
                },
            );
        }
    }
}
