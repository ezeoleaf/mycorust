//! World set-up and the per-step environment passes: weather, soil moisture,
//! zones, water flow, density, nutrient diffusion and regeneration.

use rand::Rng;

use super::{sim_dt, Simulation, SimulationState};
use crate::config::SimulationConfig;
use crate::grid::Grid;
use crate::nutrients::NutrientGrid;
use crate::types::{Zone, ZoneType};

/// Initialize nutrients with a realistic organic distribution
/// Uses multiple organic patches (like decaying matter) with noise-based variation
pub(super) fn initialize_realistic_nutrients<R: Rng>(
    nutrients: &mut NutrientGrid,
    grid_size: usize,
    rng: &mut R,
) {
    // Simple noise-like function using multiple octaves
    fn simple_noise(x: f32, y: f32, seed: u64) -> f32 {
        let mut value = 0.0;
        let mut amplitude = 1.0;
        let mut frequency = 0.1;
        let mut max_value = 0.0;

        // 4 octaves for natural variation
        for _ in 0..4 {
            let nx = (x * frequency) as i32;
            let ny = (y * frequency) as i32;
            // Simple hash-based noise
            let hash =
                ((nx.wrapping_mul(73856093) ^ ny.wrapping_mul(19349663)) as u64).wrapping_mul(seed);
            let noise = ((hash % 1000) as f32 / 1000.0) * 2.0 - 1.0;
            value += noise * amplitude;
            max_value += amplitude;
            amplitude *= 0.5;
            frequency *= 2.0;
        }
        (value / max_value + 1.0) * 0.5 // Normalize to 0..1
    }

    // Add one noisy patch to a field; `shape` turns the linear falloff into the patch profile.
    fn paint_patch(
        field: &mut Grid<f32>,
        (patch_x, patch_y): (f32, f32),
        patch_radius: f32,
        seed: u64,
        shape: impl Fn(f32, f32) -> f32,
    ) {
        let size = field.size();
        if size == 0 {
            return;
        }
        // Nothing is added beyond the radius, so only visit the patch's bounding box
        let lo = |c: f32| (c - patch_radius).floor().max(0.0) as usize;
        let hi = |c: f32| ((c + patch_radius).ceil().max(0.0) as usize).min(size - 1);
        let y0 = lo(patch_y);
        for x in lo(patch_x)..=hi(patch_x) {
            let cells = &mut field.column_mut(x)[y0..=hi(patch_y)];
            for (y, cell) in (y0..).zip(cells) {
                let dx = x as f32 - patch_x;
                let dy = y as f32 - patch_y;
                let dist = (dx * dx + dy * dy).sqrt();
                let falloff = (1.0 - (dist / patch_radius).min(1.0)).max(0.0);
                let noise = simple_noise(x as f32, y as f32, seed);
                *cell = (*cell + shape(falloff, noise)).min(1.0);
            }
        }
    }

    // Create organic patches for sugar (more widespread, like plant matter)
    let sugar_patches = 8 + rng.gen_range(0..5);
    let mut sugar_field = Grid::new(grid_size, 0.0f32);

    for _ in 0..sugar_patches {
        let patch_x = rng.gen_range(0.0..grid_size as f32);
        let patch_y = rng.gen_range(0.0..grid_size as f32);
        let patch_radius = rng.gen_range(15.0..40.0);
        let patch_intensity = rng.gen_range(0.4..0.9);
        let seed = rng.gen::<u64>();

        // Smooth falloff with noise variation
        paint_patch(
            &mut sugar_field,
            (patch_x, patch_y),
            patch_radius,
            seed,
            |falloff, noise| falloff * falloff * patch_intensity * (0.7 + 0.3 * noise),
        );
    }

    // Create concentrated patches for nitrogen (rarer, like animal waste or nitrogen-fixing zones)
    let nitrogen_patches = 3 + rng.gen_range(0..4);
    let mut nitrogen_field = Grid::new(grid_size, 0.0f32);

    for _ in 0..nitrogen_patches {
        let patch_x = rng.gen_range(0.0..grid_size as f32);
        let patch_y = rng.gen_range(0.0..grid_size as f32);
        let patch_radius = rng.gen_range(8.0..25.0);
        let patch_intensity = rng.gen_range(0.5..1.0);
        let seed = rng.gen::<u64>();

        // Sharper falloff for nitrogen (more concentrated)
        paint_patch(
            &mut nitrogen_field,
            (patch_x, patch_y),
            patch_radius,
            seed,
            |falloff, noise| falloff * falloff * falloff * patch_intensity * (0.6 + 0.4 * noise),
        );
    }

    // Add background noise for natural variation
    let background_seed = rng.gen::<u64>();
    for x in 0..grid_size {
        for y in 0..grid_size {
            let noise = simple_noise(x as f32, y as f32, background_seed);
            // Add subtle background variation
            let bg_sugar = (noise - 0.5) * 0.15; // ±15% variation
            let bg_nitrogen = (noise - 0.5) * 0.1; // ±10% variation

            nutrients.sugar[(x, y)] = (sugar_field[(x, y)] + bg_sugar).clamp(0.0, 1.0);
            nutrients.nitrogen[(x, y)] = (nitrogen_field[(x, y)] + bg_nitrogen).clamp(0.0, 1.0);
        }
    }
}

pub(super) fn create_zone(
    zones: &mut Grid<Zone>,
    center_x: usize,
    center_y: usize,
    radius: f32,
    zone_type: ZoneType,
    base_intensity: f32,
) {
    let size = zones.size();
    if size == 0 {
        return;
    }
    let radius_sq = radius * radius;
    let reach = radius.ceil().max(0.0) as usize;
    for x in center_x.saturating_sub(reach)..=(center_x + reach).min(size - 1) {
        for y in center_y.saturating_sub(reach)..=(center_y + reach).min(size - 1) {
            let dx = x as f32 - center_x as f32;
            let dy = y as f32 - center_y as f32;
            let dist_sq = dx * dx + dy * dy;
            if dist_sq <= radius_sq {
                let dist = dist_sq.sqrt();
                let intensity = base_intensity * (1.0 - (dist / radius).min(1.0));
                let zone = &mut zones[(x, y)];
                if intensity > zone.intensity {
                    zone.zone_type = zone_type;
                    zone.intensity = intensity;
                    zone.age = 0.0;
                }
            }
        }
    }
}

/// Scatter shaded and sunlit patches over a half-lit grid.
pub(super) fn initialize_light<R: Rng>(
    light: &mut Grid<f32>,
    config: &SimulationConfig,
    rng: &mut R,
) {
    light.fill(0.5);
    let size = light.size();
    if size == 0 {
        return;
    }
    let patches = [
        (config.shaded_zone_count, 0.1f32),
        (config.sunlit_zone_count, 0.9f32),
    ];
    for (count, target) in patches {
        for _ in 0..count {
            let cx = rng.gen_range(0.0..size as f32);
            let cy = rng.gen_range(0.0..size as f32);
            let radius: f32 = rng.gen_range(12.0..25.0);
            let lo = |c: f32| (c - radius).floor().max(0.0) as usize;
            let hi = |c: f32| ((c + radius).ceil().max(0.0) as usize).min(size - 1);
            for x in lo(cx)..=hi(cx) {
                for y in lo(cy)..=hi(cy) {
                    let dist = ((x as f32 - cx).powi(2) + (y as f32 - cy).powi(2)).sqrt();
                    if dist < radius {
                        let blend = 1.0 - dist / radius;
                        let cell = &mut light[(x, y)];
                        *cell += (target - *cell) * blend;
                    }
                }
            }
        }
    }
}

/// Region `(x0, x1, y0, y1)`, inclusive, of interior cells.
type Region = (usize, usize, usize, usize);

/// Neighbour weights `(left, right, up, down)` = `(x-1, x+1, y-1, y+1)`; they sum to 1.
type Weights = (f32, f32, f32, f32);

/// One Jacobi relaxation step over `region`: reads `front`, writes `back`.
fn diffuse_region(
    front: &Grid<f32>,
    back: &mut Grid<f32>,
    (x0, x1, y0, y1): Region,
    (w_left, w_right, w_up, w_down): Weights,
    rate: f32,
) {
    for x in x0..=x1 {
        let left = front.column(x - 1);
        let mid = front.column(x);
        let right = front.column(x + 1);
        let out = back.column_mut(x);
        for y in y0..=y1 {
            let avg =
                left[y] * w_left + right[y] * w_right + mid[y - 1] * w_up + mid[y + 1] * w_down;
            out[y] = mid[y] + rate * (avg - mid[y]);
        }
    }
}

fn copy_region(from: &Grid<f32>, to: &mut Grid<f32>, (x0, x1, y0, y1): Region) {
    for x in x0..=x1 {
        to.column_mut(x)[y0..=y1].copy_from_slice(&from.column(x)[y0..=y1]);
    }
}

impl Simulation {
    // Weather: Update weather conditions
    pub(super) fn update_weather<R: Rng>(&mut self, rng: &mut R) {
        if self.config.weather_enabled {
            self.state.weather.seasonal_cycle_enabled = self.config.seasonal_cycles_enabled;
            self.state.weather.update(sim_dt(), rng);
        }
    }

    // Update soil moisture system
    pub(super) fn update_soil_moisture(&mut self) {
        let config = &self.config;
        if !config.soil_moisture_enabled {
            return;
        }
        let SimulationState {
            soil_moisture,
            soil_moisture_back,
            weather,
            ..
        } = &mut self.state;
        let size = soil_moisture.size();
        if soil_moisture_back.size() != size {
            *soil_moisture_back = soil_moisture.clone();
        } else {
            soil_moisture_back
                .as_mut_slice()
                .copy_from_slice(soil_moisture.as_slice());
        }

        let rate = config.moisture_diffusion_rate;
        for x in 1..size.saturating_sub(1) {
            let left = soil_moisture_back.column(x - 1);
            let mid = soil_moisture_back.column(x);
            let right = soil_moisture_back.column(x + 1);
            let out = soil_moisture.column_mut(x);
            for y in 1..size - 1 {
                let avg = (left[y] + right[y] + mid[y - 1] + mid[y + 1]) / 4.0;
                out[y] = mid[y] * (1.0 - rate) + avg * rate;
            }
        }

        // Rain adds moisture
        let rain_moisture = if config.weather_enabled && weather.rain > 0.1 {
            weather.rain * config.moisture_rain_gain
        } else {
            0.0
        };
        // Keep minimum moisture based on humidity
        let min_moisture = if config.weather_enabled {
            weather.humidity * 0.3
        } else {
            0.0
        };
        // Moisture decay (evaporation)
        let decay = config.moisture_decay_rate;
        for cell in soil_moisture.as_mut_slice() {
            *cell = ((*cell + rain_moisture).min(1.0) * decay).max(min_moisture);
        }
    }

    pub(super) fn decay_memory_and_signals(&mut self) {
        // Network Intelligence: Decay memory
        if self.config.memory_enabled {
            let decay_rate = self.config.memory_decay_rate;
            for cell in self.state.nutrient_memory.as_mut_slice() {
                *cell *= decay_rate;
            }
        }

        // Network Intelligence: Decay signals on hyphae
        if self.config.signal_propagation_enabled {
            let decay_rate = self.config.signal_decay_rate;
            for h in &mut self.state.hyphae {
                h.signal_received *= decay_rate;
            }
        }
    }

    // Update flow field (water flow direction and strength)
    pub(super) fn update_flow_field<R: Rng>(&mut self, rng: &mut R) {
        let config = &self.config;
        if !config.flow_enabled {
            self.state.flow_vx = 0.0;
            self.state.flow_vy = 0.0;
            return;
        }

        // Base flow direction with random variation
        let mut flow_dir = config.flow_direction;
        if config.flow_variation > 0.0 {
            flow_dir += rng.gen_range(-config.flow_variation..config.flow_variation);
        }

        // Weather affects flow: rain increases flow strength
        let flow_strength = if config.weather_enabled {
            let rain_boost = 1.0 + self.state.weather.rain * 0.5; // Rain increases flow
            config.flow_strength * rain_boost.min(1.5) // Cap at 1.5x
        } else {
            config.flow_strength
        };

        self.state.flow_vx = flow_strength * flow_dir.cos();
        self.state.flow_vy = flow_strength * flow_dir.sin();
    }

    // Update zones: grow zones over time, competitors consume nutrients
    pub(super) fn update_zones(&mut self) {
        let config = &self.config;
        if !config.zones_enabled {
            return;
        }
        let SimulationState {
            zones, nutrients, ..
        } = &mut self.state;
        let cells = zones
            .as_mut_slice()
            .iter_mut()
            .zip(nutrients.sugar.as_mut_slice())
            .zip(nutrients.nitrogen.as_mut_slice());
        for ((zone, sugar), nitrogen) in cells {
            if zone.zone_type == ZoneType::None {
                continue;
            }
            // Zones grow slowly over time
            zone.age += 0.01;
            if zone.intensity < 1.0 {
                zone.intensity = (zone.intensity + config.zone_growth_rate).min(1.0);
            }

            // Competitors consume nutrients in their zone
            if zone.zone_type == ZoneType::Competitor {
                let consumption = config.competitor_nutrient_consumption * zone.intensity;
                *sugar = (*sugar - consumption).max(0.0);
                *nitrogen = (*nitrogen - consumption * 0.7).max(0.0);
            }
        }
    }

    // Mycelial Density + Self-Inhibition: Update density map
    pub(super) fn update_density_map(&mut self) {
        let config = &self.config;
        if !config.density_inhibition_enabled {
            return;
        }
        let SimulationState {
            density_map,
            hyphae,
            ..
        } = &mut self.state;
        let size = density_map.size();
        if size == 0 {
            return;
        }

        // Decay density map over time
        let decay_rate = config.density_decay_rate;
        for cell in density_map.as_mut_slice() {
            *cell *= decay_rate;
        }

        // Add density based on current hyphae positions (smoothed over the 3×3 neighbourhood)
        let resolution = config.density_map_resolution as f32;
        for h in hyphae.iter().filter(|h| h.alive) {
            let density_x = ((h.x * resolution) as usize).min(size - 1);
            let density_y = ((h.y * resolution) as usize).min(size - 1);
            for dx in -1isize..=1 {
                for dy in -1isize..=1 {
                    let nx = (density_x as isize + dx).max(0) as usize;
                    let ny = (density_y as isize + dy).max(0) as usize;
                    if nx < size && ny < size {
                        // Weight decreases with distance
                        let dist = ((dx * dx + dy * dy) as f32).sqrt();
                        let weight = if dist < 0.1 { 1.0 } else { 1.0 / (1.0 + dist) };
                        density_map[(nx, ny)] += weight;
                    }
                }
            }
        }
    }

    // diffuse nutrients (LOD: bounding box around living hyphae)
    pub(super) fn diffuse_nutrients(&mut self) {
        let config = &self.config;
        let state = &mut self.state;
        let grid_size = config.grid_size;
        if grid_size < 3 {
            return;
        }

        // Compute bounding box around alive hyphae
        let mut minx = grid_size - 2;
        let mut miny = grid_size - 2;
        let mut maxx = 1;
        let mut maxy = 1;
        for h in state.hyphae.iter().filter(|h| h.alive) {
            let xi = h.x as usize;
            let yi = h.y as usize;
            if xi > 0 && yi > 0 && xi < grid_size - 1 && yi < grid_size - 1 {
                minx = minx.min(xi);
                miny = miny.min(yi);
                maxx = maxx.max(xi);
                maxy = maxy.max(yi);
            }
        }
        let pad = 6usize;
        let x0 = 1.max(minx.saturating_sub(pad));
        let y0 = 1.max(miny.saturating_sub(pad));
        let x1 = (grid_size - 2).min(maxx.saturating_add(pad));
        let y1 = (grid_size - 2).min(maxy.saturating_add(pad));
        if x0 > x1 || y0 > y1 {
            return; // No hyphae on the grid
        }
        let region = (x0, x1, y0, y1);

        // Weather: Apply weather effects to nutrient diffusion
        let diffusion_rate = if config.weather_enabled {
            config.diffusion_rate * state.weather.nutrient_diffusion_multiplier()
        } else {
            config.diffusion_rate
        };

        // Directional flow: water carries nutrients downstream, so each cell
        // takes more from its upstream neighbour (up to a 30% bias).
        let (flow_vx, flow_vy) = (state.flow_vx, state.flow_vy);
        let flow_mag = (flow_vx * flow_vx + flow_vy * flow_vy).sqrt();
        let base_weight = 0.25; // Base weight for each neighbor (isotropic)
        let flow_weight = flow_mag * 0.3;
        // Positive flow_vx means flow toward +x, so the upstream neighbour is x - 1
        let w_left = base_weight + flow_vx.max(0.0) * flow_weight;
        let w_right = base_weight - flow_vx.min(0.0) * flow_weight;
        let w_up = base_weight + flow_vy.max(0.0) * flow_weight;
        let w_down = base_weight - flow_vy.min(0.0) * flow_weight;
        let total = w_left + w_right + w_up + w_down;
        let weights = (
            w_left / total,
            w_right / total,
            w_up / total,
            w_down / total,
        );

        let SimulationState {
            nutrients,
            nutrients_back,
            ..
        } = state;
        if nutrients_back.size() != grid_size {
            *nutrients_back = NutrientGrid::new(grid_size);
        }

        diffuse_region(
            &nutrients.sugar,
            &mut nutrients_back.sugar,
            region,
            weights,
            diffusion_rate,
        );
        copy_region(&nutrients_back.sugar, &mut nutrients.sugar, region);

        // Nitrogen diffusion (slower, same directional flow)
        diffuse_region(
            &nutrients.nitrogen,
            &mut nutrients_back.nitrogen,
            region,
            weights,
            diffusion_rate * 0.7,
        );
        copy_region(&nutrients_back.nitrogen, &mut nutrients.nitrogen, region);
    }

    pub(super) fn regenerate_nutrients<R: Rng>(&mut self, rng: &mut R) {
        let config = &self.config;
        if config.nutrient_regen_rate <= 0.0 || config.nutrient_regen_samples == 0 {
            return;
        }
        if config.grid_size < 3 {
            return;
        }
        let regen_rate = config.nutrient_regen_rate;
        let floor = config.nutrient_regen_floor;
        let grid_limit = config.grid_size - 1;
        let nutrients = &mut self.state.nutrients;
        for _ in 0..config.nutrient_regen_samples {
            let x = rng.gen_range(1..grid_limit);
            let y = rng.gen_range(1..grid_limit);
            let sugar = &mut nutrients.sugar[(x, y)];
            if *sugar < floor {
                *sugar = (*sugar + regen_rate).min(floor);
            }
            let nitrogen = &mut nutrients.nitrogen[(x, y)];
            if *nitrogen < floor * 0.6 {
                *nitrogen = (*nitrogen + regen_rate * 0.6).min(floor * 0.6);
            }
        }
    }
}
