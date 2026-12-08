//! Spores and fruiting bodies.

use rand::Rng;

use super::{in_bounds, sim_dt, Simulation, SimulationState, SpatialHash, SPATIAL_CELL};
use crate::hypha::Hypha;
use crate::spore::Spore;
use crate::types::FruitBody;

/// What one species has to fruit with.
#[derive(Clone, Copy, Default)]
struct Colony {
    hyphae_count: usize,
    total_energy: f32,
    weighted_x: f32,
    weighted_y: f32,
    first_alive_position: Option<(f32, f32)>,
}

impl Simulation {
    // spores
    pub(super) fn update_spores<R: Rng>(&mut self, rng: &mut R) {
        let config = &self.config;
        let SimulationState {
            spores,
            hyphae,
            nutrients,
            weather,
            ..
        } = &mut self.state;

        // Weather: Apply weather effects to spore germination
        // Lower threshold = easier germination (multiplier > 1 means easier)
        let germination_threshold = if config.weather_enabled {
            let multiplier = weather.spore_germination_multiplier();
            config.spore_germination_threshold / multiplier.max(0.1)
        } else {
            config.spore_germination_threshold
        };

        for spore in spores.iter_mut() {
            if !spore.alive {
                continue;
            }
            spore.x += spore.vx;
            spore.y += spore.vy;
            spore.age += 0.01;
            spore.vx += rng.gen_range(-0.02..0.02);
            spore.vy += rng.gen_range(-0.02..0.02);
            if spore.x < 1.0
                || spore.x >= config.grid_size as f32 - 1.0
                || spore.y < 1.0
                || spore.y >= config.grid_size as f32 - 1.0
            {
                spore.alive = false;
                continue;
            }
            let xi = spore.x as usize;
            let yi = spore.y as usize;
            if nutrients.total_at(xi, yi) > germination_threshold {
                hyphae.push(Hypha {
                    last_nutrient_location: Some((spore.x, spore.y)), // Remember where we germinated
                    ..Hypha::new(
                        spore.x,
                        spore.y,
                        rng.gen_range(0.0..std::f32::consts::TAU),
                        spore.species,
                    )
                });
                spore.alive = false;
            }
        }
        spores.retain(|s| s.alive && s.age < config.spore_max_age);
    }

    // fruiting - the species with the most energy gets to try
    pub(super) fn try_fruiting<R: Rng>(&mut self, rng: &mut R) {
        let grid_size = self.config.grid_size;
        let mut colonies = vec![Colony::default(); self.config.species_count()];
        for h in self.state.hyphae.iter().filter(|h| h.alive) {
            let Some(colony) = colonies.get_mut(h.species as usize) else {
                continue;
            };
            colony.hyphae_count += 1;
            colony.total_energy += h.energy;
            colony.weighted_x += h.x * h.energy;
            colony.weighted_y += h.y * h.energy;
            if colony.first_alive_position.is_none() {
                colony.first_alive_position = Some((h.x, h.y));
            }
        }
        self.state.fruit_cooldown_timer = (self.state.fruit_cooldown_timer - sim_dt()).max(0.0);

        let Some((species, colony)) = colonies
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_energy.total_cmp(&b.1.total_energy))
        else {
            return;
        };
        let hyphae_count = colony.hyphae_count;
        let total_energy = colony.total_energy;
        if self.state.fruit_cooldown_timer > 0.0
            || hyphae_count < self.config.fruiting_min_hyphae
            || total_energy < self.config.fruiting_threshold_total_energy
        {
            return;
        }

        let (mut cx, mut cy) = if total_energy > 0.0 {
            (
                colony.weighted_x / total_energy,
                colony.weighted_y / total_energy,
            )
        } else {
            colony
                .first_alive_position
                .unwrap_or((grid_size as f32 / 2.0, grid_size as f32 / 2.0))
        };

        // Add slight randomness to avoid stacking and promote exploration
        cx += rng.gen_range(-1.5..1.5);
        cy += rng.gen_range(-1.5..1.5);

        // Clamp to playable area
        let min_bound = 1.0;
        let max_bound = (grid_size as f32 - 2.0).max(min_bound);
        cx = cx.clamp(min_bound, max_bound);
        cy = cy.clamp(min_bound, max_bound);
        if !in_bounds(cx, cy, grid_size) {
            return;
        }

        let grid_x = cx.round() as usize;
        let grid_y = cy.round() as usize;
        let (target_cell, best_nutrient) = {
            let mut best_cell = (grid_x, grid_y);
            let nutrients = &self.state.nutrients;
            let mut best = nutrients.total_at(grid_x, grid_y);

            if best < self.config.fruiting_spawn_nutrient_threshold {
                let search_radius = 6isize;
                let gx_i = grid_x as isize;
                let gy_i = grid_y as isize;
                for dx in -search_radius..=search_radius {
                    for dy in -search_radius..=search_radius {
                        let nx = gx_i + dx;
                        let ny = gy_i + dy;
                        if nx <= 0
                            || ny <= 0
                            || nx >= (grid_size as isize - 1)
                            || ny >= (grid_size as isize - 1)
                        {
                            continue;
                        }
                        let dist = ((dx * dx + dy * dy) as f32).sqrt();
                        if dist > search_radius as f32 {
                            continue;
                        }
                        let nu = nutrients.total_at(nx as usize, ny as usize);
                        if nu > best {
                            best = nu;
                            best_cell = (nx as usize, ny as usize);
                        }
                    }
                }
            }

            (best_cell, best)
        };

        let spawn_threshold = self.config.fruiting_spawn_nutrient_threshold;
        let relaxed_threshold = spawn_threshold * 0.65;
        let (tx, ty) = target_cell;
        let species = species as u8;

        if best_nutrient >= spawn_threshold
            || (best_nutrient >= relaxed_threshold && rng.gen_bool(0.35))
        {
            self.spawn_fruit_body_at(rng, tx, ty, false, species);
            return;
        }

        // Too poor a spot: count the failure, and fall back once there are enough
        let attempts = self.state.fruiting_failed_attempts.saturating_add(1);
        let max_attempts = self.config.fruiting_failed_attempts_before_fallback.max(1);
        let fallback_due = attempts >= self.config.fruiting_failed_attempts_before_fallback;
        let fallback_allowed = best_nutrient >= self.config.fruiting_fallback_threshold
            || (hyphae_count >= self.config.fruiting_min_hyphae * 2
                && total_energy >= self.config.fruiting_threshold_total_energy * 1.4);
        if fallback_due && fallback_allowed && self.spawn_fruit_body_at(rng, tx, ty, true, species)
        {
            return;
        }
        self.state.fruiting_failed_attempts = attempts.min(max_attempts);
    }

    fn spawn_fruit_body_at<R: Rng>(
        &mut self,
        rng: &mut R,
        grid_x: usize,
        grid_y: usize,
        fallback: bool,
        species: u8,
    ) -> bool {
        let grid_size = self.config.grid_size;
        if grid_x == 0 || grid_y == 0 || grid_x + 1 >= grid_size || grid_y + 1 >= grid_size {
            return false;
        }
        if self.state.obstacles[(grid_x, grid_y)] {
            return false;
        }

        let jitter = 0.35f32;
        let min_bound = 1.0;
        let max_bound = (grid_size as f32 - 2.0).max(min_bound);
        let mut cx = grid_x as f32 + rng.gen_range(-jitter..jitter);
        let mut cy = grid_y as f32 + rng.gen_range(-jitter..jitter);
        cx = cx.clamp(min_bound, max_bound);
        cy = cy.clamp(min_bound, max_bound);

        let lifespan = if self.config.fruiting_lifespan_max > self.config.fruiting_lifespan_min {
            rng.gen_range(self.config.fruiting_lifespan_min..self.config.fruiting_lifespan_max)
        } else {
            self.config.fruiting_lifespan_min
        };
        let initial_release_age =
            (lifespan * self.config.fruiting_spore_release_fraction).clamp(0.0, lifespan.max(0.0));

        self.state.fruit_bodies.push(FruitBody {
            x: cx,
            y: cy,
            age: 0.0,
            energy: 0.0,
            lifespan,
            released_spores: false,
            next_spore_release_age: initial_release_age,
            species,
        });

        if fallback {
            let radius = 2;
            let grid_x_i = grid_x as isize;
            let grid_y_i = grid_y as isize;
            for dx in -radius..=radius {
                for dy in -radius..=radius {
                    let nx = grid_x_i + dx;
                    let ny = grid_y_i + dy;
                    if nx <= 0
                        || ny <= 0
                        || nx >= grid_size as isize - 1
                        || ny >= grid_size as isize - 1
                    {
                        continue;
                    }
                    let dist = ((dx * dx + dy * dy) as f32).sqrt();
                    if dist > radius as f32 {
                        continue;
                    }
                    let falloff = (1.0 - dist / radius as f32).max(0.0);
                    let sugar_amount = self.config.nutrient_regen_rate * 4.0 * falloff;
                    let nitrogen_amount = self.config.nutrient_regen_rate * 2.0 * falloff;
                    self.state
                        .nutrients
                        .add_sugar(nx as usize, ny as usize, sugar_amount);
                    self.state
                        .nutrients
                        .add_nitrogen(nx as usize, ny as usize, nitrogen_amount);
                }
            }
        }

        self.state.fruit_cooldown_timer = self.config.fruiting_cooldown;
        self.state.fruiting_failed_attempts = 0;
        true
    }

    // Energy transfer from hyphae to fruiting bodies - use spatial grid and handle lifecycle
    pub(super) fn update_fruit_bodies<R: Rng>(&mut self, rng: &mut R) {
        let grid_size = self.config.grid_size;
        let config = &self.config;
        let SimulationState {
            fruit_bodies,
            hyphae,
            spatial,
            nutrients,
            ..
        } = &mut self.state;

        // Increased transfer radius to allow more hyphae to contribute to fruiting body growth
        let transfer_radius = 20.0f32;
        let transfer_radius_sq = transfer_radius * transfer_radius;
        let transfer_cell_range = (transfer_radius / SPATIAL_CELL).ceil() as isize;
        let mut fruit_spore_events: Vec<(f32, f32, u8)> = Vec::new();
        let mut fruit_deaths: Vec<(usize, f32, bool)> = Vec::new();

        for (idx, f) in fruit_bodies.iter_mut().enumerate() {
            f.age += 0.01;
            let mut total_transfer = 0.0f32;

            // Use spatial grid to find nearby hyphae of the fruit body's own species
            let bx = SpatialHash::coord(f.x);
            let by = SpatialHash::coord(f.y);
            for cx in (bx - transfer_cell_range)..=(bx + transfer_cell_range) {
                for cy in (by - transfer_cell_range)..=(by + transfer_cell_range) {
                    for &h_idx in spatial.bucket(cx, cy) {
                        let Some(h) = hyphae.get_mut(h_idx as usize) else {
                            continue;
                        };
                        // Lower energy threshold - allow energy transfer from hyphae with lower energy
                        // This allows more hyphae to contribute to fruiting body growth
                        if !h.alive || h.species != f.species || h.energy < 0.05 {
                            continue;
                        }
                        let dx = f.x - h.x;
                        let dy = f.y - h.y;
                        let dist_sq = dx * dx + dy * dy;

                        if dist_sq < transfer_radius_sq && dist_sq > 0.1 {
                            let dist = dist_sq.sqrt();
                            // Transfer rate falls off linearly with distance:
                            // at close range 0.08, at max distance 0.02
                            let distance_factor = (1.0 - dist / transfer_radius).max(0.0);
                            let transfer_rate = 0.02 + 0.06 * distance_factor;
                            // Transfer is proportional to hypha energy, capped per hypha
                            let transfer = (h.energy * transfer_rate).min(0.12);
                            if transfer > 0.0001 {
                                h.energy = (h.energy - transfer).max(0.0);
                                total_transfer += transfer;
                            }
                        }
                    }
                }
            }

            // Apply energy transfer to fruiting body
            f.energy = (f.energy + total_transfer).min(1.0);

            // Fruiting bodies have minimal energy decay (metabolism)
            // They should maintain energy if they receive it from hyphae
            f.energy *= 0.9998; // Extremely slow decay (0.02% per frame)

            let release_interval =
                (config.fruiting_spore_release_interval.max(0.01) * f.lifespan).max(0.1);
            while f.age >= f.next_spore_release_age && f.next_spore_release_age < f.lifespan {
                fruit_spore_events.push((f.x, f.y, f.species));
                f.released_spores = true;
                f.next_spore_release_age += release_interval;
            }

            if f.age >= f.lifespan {
                fruit_deaths.push((idx, f.energy, !f.released_spores));
            }
        }

        // Handle fruit body deaths: nutrient return + removal
        for (idx, energy, needs_final_release) in fruit_deaths.into_iter().rev() {
            let f = fruit_bodies.swap_remove(idx);
            if needs_final_release {
                fruit_spore_events.push((f.x, f.y, f.species));
            }
            let nutrient_return = energy * config.fruiting_nutrient_return_fraction;
            if nutrient_return <= 0.0 {
                continue;
            }
            let radius = 3;
            let center_x = f.x.round() as isize;
            let center_y = f.y.round() as isize;
            for dx in -radius..=radius {
                for dy in -radius..=radius {
                    let nx = center_x + dx;
                    let ny = center_y + dy;
                    if nx < 0 || ny < 0 || nx >= grid_size as isize || ny >= grid_size as isize {
                        continue;
                    }
                    let dist = ((dx * dx + dy * dy) as f32).sqrt();
                    if dist > radius as f32 {
                        continue;
                    }
                    let falloff = (1.0 - dist / radius as f32).max(0.0);
                    let sugar_amount = nutrient_return * 0.7 * falloff * 0.4;
                    let nitrogen_amount = nutrient_return * 0.3 * falloff * 0.4;
                    nutrients.add_sugar(nx as usize, ny as usize, sugar_amount);
                    nutrients.add_nitrogen(nx as usize, ny as usize, nitrogen_amount);
                }
            }
        }

        // Process all queued spore releases
        for (fx, fy, species) in fruit_spore_events {
            let spore_radius = self.config.fruiting_spore_radius.max(1.0);
            for _ in 0..self.config.fruiting_spore_count {
                let angle = rng.gen_range(0.0..std::f32::consts::TAU);
                let distance = rng.gen_range(0.5..spore_radius);
                let sx = fx + angle.cos() * distance;
                let sy = fy + angle.sin() * distance;
                if !in_bounds(sx, sy, grid_size) {
                    continue;
                }
                let vel_angle = rng.gen_range(0.0..std::f32::consts::TAU);
                let speed = rng.gen_range(0.02..self.config.fruiting_spore_drift.max(0.05));
                let vx = vel_angle.cos() * speed;
                let vy = vel_angle.sin() * speed;
                self.state.spores.push(Spore {
                    x: sx,
                    y: sy,
                    vx,
                    vy,
                    alive: true,
                    age: 0.0,
                    species,
                });

                // Occasionally germinate immediately into a new hypha for faster colonization
                if rng.gen_bool(0.3) {
                    let hx = sx + rng.gen_range(-0.5..0.5);
                    let hy = sy + rng.gen_range(-0.5..0.5);
                    if in_bounds(hx, hy, grid_size) {
                        self.spawn_hypha_of_species(rng, hx, hy, species);
                    }
                }
            }
        }
    }
}
