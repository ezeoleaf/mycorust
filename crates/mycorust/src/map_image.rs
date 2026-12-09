//! Maps from pictures: a painted map, or a screenshot of one, read cell by
//! cell into a transit scenario.
//!
//! Colours are read by what they look like, not matched exactly:
//! - blue is water, and so is anything transparent or outside the picture
//! - a red dot is a town; the largest dot is where the mycelium starts
//! - green, and anything light, is level ground
//! - anything else is high ground, the higher the darker it is

use std::error::Error;
use std::path::Path;

use image::RgbaImage;
use mycorust_mycelium::grid::Grid;
use mycorust_mycelium::transit::{Scenario, Town, GRID_RANGE};

/// File extensions `--scenario` reads as a picture rather than a map file.
const PICTURES: &[&str] = &["png", "jpg", "jpeg", "gif", "bmp", "webp", "tif", "tiff"];

/// Land lighter than this is level; land darker than `HIGHEST` is as high as it gets.
const LEVEL: f32 = 0.85;
const HIGHEST: f32 = 0.1;
/// A dot counts as a town from this share of a cell's area up; smaller specks are noise.
const SMALLEST_DOT: f32 = 0.5;
/// A town on the edge of the picture is moved this far in, in cells, to leave room for its food.
const EDGE: f32 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Ground {
    Water,
    Town,
    /// Height, from 0 (level) to 1.
    Land(f32),
}

fn ground(pixel: [u8; 4]) -> Ground {
    let [r, g, b, a] = pixel.map(|channel| channel as f32 / 255.0);
    if a < 0.5 {
        return Ground::Water;
    }
    if r > 0.55 && g < 0.4 && b < 0.4 && r - g.max(b) > 0.35 {
        return Ground::Town;
    }
    // Blue, from navy to the pale blue of a street map, but not purple
    if b >= g && b > r + 0.08 && r <= g + 0.1 {
        return Ground::Water;
    }
    if g > r && g > b {
        return Ground::Land(0.0);
    }
    let brightness = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    Ground::Land(((LEVEL - brightness) / (LEVEL - HIGHEST)).clamp(0.0, 1.0))
}

/// The scenario for `--scenario`: a built-in map, a map file, or a picture
/// brought onto a grid of up to `size` cells a side.
pub fn open_map(map: &str, size: usize) -> Result<Scenario, Box<dyn Error>> {
    let path = Path::new(map);
    let extension = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    if !PICTURES.contains(&extension.to_lowercase().as_str()) {
        return Ok(Scenario::open(map)?);
    }
    let image = image::open(path).map_err(|e| format!("Cannot read {}: {}", map, e))?;
    let name = path.file_stem().and_then(|s| s.to_str()).unwrap_or("map");
    Ok(scenario_from_image(&image.to_rgba8(), name, size)?)
}

/// Read a picture as a map of up to `size` cells a side. The picture's longer
/// side fills the grid; the rest of the square is sea.
pub fn scenario_from_image(image: &RgbaImage, name: &str, size: usize) -> Result<Scenario, String> {
    let (smallest, largest) = GRID_RANGE;
    let (width, height) = image.dimensions();
    let longest = width.max(height) as usize;
    if longest < smallest {
        return Err(format!(
            "The picture is {width} by {height} pixels: a map needs {smallest} or more on its longer side"
        ));
    }
    let size = size.clamp(smallest, largest).min(longest);
    let pixels_per_cell = longest as f32 / size as f32;
    let left = (longest as f32 - width as f32) / 2.0;
    let top = (longest as f32 - height as f32) / 2.0;
    // Middle of a pixel, in cells
    let place = |x: f32, y: f32| {
        (
            (x + 0.5 + left) / pixels_per_cell,
            (y + 0.5 + top) / pixels_per_cell,
        )
    };

    let mut wet = Grid::new(size, 0u32);
    let mut dry = Grid::new(size, 0u32);
    let mut heights = Grid::new(size, 0.0f32);
    let mut marked = vec![false; (width * height) as usize];
    for (x, y, pixel) in image.enumerate_pixels() {
        let (cx, cy) = place(x as f32, y as f32);
        let cell = ((cx as usize).min(size - 1), (cy as usize).min(size - 1));
        match ground(pixel.0) {
            Ground::Water => wet[cell] += 1,
            Ground::Town => {
                dry[cell] += 1;
                marked[(y * width + x) as usize] = true;
            }
            Ground::Land(height) => {
                dry[cell] += 1;
                heights[cell] += height;
            }
        }
    }

    let mut water = Grid::new(size, false);
    let mut relief = Grid::new(size, 0.0);
    for x in 0..size {
        for y in 0..size {
            let land = dry[(x, y)];
            water[(x, y)] = wet[(x, y)] >= land;
            if land > 0 {
                relief[(x, y)] = heights[(x, y)] / land as f32;
            }
        }
    }

    // Every dot is a town, on the middle of its pixels
    let smallest_dot = SMALLEST_DOT * pixels_per_cell * pixels_per_cell;
    let mut dots: Vec<(f32, f32, usize)> = Vec::new();
    let mut spreading = Vec::new();
    for start in 0..marked.len() {
        if !marked[start] {
            continue;
        }
        marked[start] = false;
        spreading.push(start);
        let (mut sum_x, mut sum_y, mut area) = (0.0, 0.0, 0usize);
        while let Some(pixel) = spreading.pop() {
            let (x, y) = (pixel as u32 % width, pixel as u32 / width);
            sum_x += x as f32;
            sum_y += y as f32;
            area += 1;
            for (nx, ny) in [
                (x.wrapping_sub(1), y),
                (x + 1, y),
                (x, y.wrapping_sub(1)),
                (x, y + 1),
            ] {
                let next = (ny as usize) * width as usize + nx as usize;
                if nx < width && ny < height && marked[next] {
                    marked[next] = false;
                    spreading.push(next);
                }
            }
        }
        if area as f32 >= smallest_dot {
            let (x, y) = place(sum_x / area as f32, sum_y / area as f32);
            let inner = EDGE..=size as f32 - EDGE;
            dots.push((
                x.clamp(*inner.start(), *inner.end()),
                y.clamp(*inner.start(), *inner.end()),
                area,
            ));
        }
    }
    if dots.len() < 2 {
        return Err(format!(
            "The picture shows {} towns: mark at least two, each with a red dot",
            dots.len()
        ));
    }
    // What is under a dot cannot be seen, and its soft edge reads as rock: level it
    for &(dot_x, dot_y, area) in &dots {
        let reach = (area as f32 / std::f32::consts::PI).sqrt() / pixels_per_cell + 1.0;
        for x in 0..size {
            for y in 0..size {
                let (dx, dy) = (x as f32 + 0.5 - dot_x, y as f32 + 0.5 - dot_y);
                if dx * dx + dy * dy <= reach * reach {
                    relief[(x, y)] = 0.0;
                }
            }
        }
    }
    // Numbered as they are read: from the top down, left to right
    dots.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.total_cmp(&b.0)));
    let home = (0..dots.len())
        .rev()
        .max_by_key(|&dot| dots[dot].2)
        .unwrap_or(0);
    let towns = dots
        .iter()
        .enumerate()
        .map(|(i, &(x, y, _))| Town {
            name: format!("Town {}", i + 1),
            x,
            y,
        })
        .collect();

    Scenario {
        name: name.to_lowercase(),
        title: name.to_owned(),
        grid_size: size,
        km_per_cell: 1.0,
        towns,
        home,
        farms: Vec::new(),
        water,
        relief,
        rail: Vec::new(),
    }
    .checked()
    .map_err(|e| format!("{e} (towns are numbered from the top of the picture down)"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    const SEA: Rgba<u8> = Rgba([40, 90, 200, 255]);
    const GRASS: Rgba<u8> = Rgba([90, 170, 80, 255]);
    const ROCK: Rgba<u8> = Rgba([110, 70, 40, 255]);
    const DOT: Rgba<u8> = Rgba([230, 30, 30, 255]);

    /// A green island in the sea, 200 by 120 pixels, with a ridge of rock.
    fn island() -> RgbaImage {
        let mut image = RgbaImage::from_pixel(200, 120, SEA);
        fill(&mut image, (20, 20), (180, 100), GRASS);
        fill(&mut image, (96, 20), (104, 80), ROCK);
        image
    }

    fn fill(image: &mut RgbaImage, from: (u32, u32), to: (u32, u32), colour: Rgba<u8>) {
        for x in from.0..to.0 {
            for y in from.1..to.1 {
                image.put_pixel(x, y, colour);
            }
        }
    }

    #[test]
    fn colours_are_read_by_what_they_look_like() {
        let read = |r, g, b| ground([r, g, b, 255]);
        for sea in [[0, 0, 255], [170, 211, 223], [144, 218, 238], [20, 40, 120]] {
            assert_eq!(read(sea[0], sea[1], sea[2]), Ground::Water, "{sea:?}");
        }
        assert_eq!(ground([0, 160, 0, 0]), Ground::Water);
        for dot in [[255, 0, 0], [220, 40, 50], [160, 20, 20]] {
            assert_eq!(read(dot[0], dot[1], dot[2]), Ground::Town, "{dot:?}");
        }
        // Greens, white, and the beige and pink of a street map are level ground
        for plain in [
            [0, 160, 0],
            [173, 209, 158],
            [255, 255, 255],
            [242, 239, 233],
        ] {
            assert_eq!(
                read(plain[0], plain[1], plain[2]),
                Ground::Land(0.0),
                "{plain:?}"
            );
        }
        assert!(matches!(read(232, 146, 162), Ground::Land(h) if h < 0.3));
        // Rock is high, and the darker the higher
        let height = |r, g, b| match read(r, g, b) {
            Ground::Land(height) => height,
            other => panic!("{other:?}"),
        };
        assert!(height(128, 128, 128) > 0.3);
        assert!(height(110, 70, 40) > height(128, 128, 128));
        assert_eq!(height(0, 0, 0), 1.0);
        assert!(height(128, 0, 255) > 0.5, "purple is not water");
    }

    #[test]
    fn a_painted_island_becomes_a_map() {
        let mut image = island();
        fill(&mut image, (40, 60), (44, 64), DOT);
        fill(&mut image, (150, 30), (158, 38), DOT);
        fill(&mut image, (60, 96), (64, 102), DOT); // Half in the sea
        image.put_pixel(120, 50, DOT); // A speck

        let map = scenario_from_image(&image, "Island", 100).unwrap();
        assert_eq!(
            (map.name.as_str(), map.title.as_str()),
            ("island", "Island")
        );
        assert_eq!((map.grid_size, map.km_per_cell), (100, 1.0));
        assert!(map.rail.is_empty());

        // Two pixels to a cell, with the picture in the middle: 20 cells of sea above and below
        assert!(map.water[(50, 10)] && map.water[(50, 90)] && map.water[(2, 50)]);
        assert!(map.water[(50, 25)] && !map.water[(30, 40)] && !map.water[(89, 69)]);
        assert_eq!(map.relief[(30, 40)], 0.0);
        assert!(map.relief[(50, 40)] > 0.6);
        assert_eq!(map.relief[(50, 65)], 0.0);

        // Read from the top down; the largest dot is home
        let places: Vec<(f32, f32)> = map.towns.iter().map(|t| (t.x, t.y)).collect();
        assert_eq!(places, vec![(77.0, 37.0), (21.0, 51.0), (31.0, 69.5)]);
        assert_eq!(map.towns[map.home].name, "Town 1");
        // The town on the shore stands on dry land
        assert!(!map.water[(31, 70)]);

        // A dot painted on the rock leaves level ground around it
        fill(&mut image, (98, 40), (102, 44), DOT);
        let map = scenario_from_image(&image, "Island", 100).unwrap();
        assert_eq!(map.towns[1].name, "Town 2");
        assert_eq!((map.towns[1].x, map.towns[1].y), (50.0, 41.0));
        assert_eq!(map.relief[(50, 41)], 0.0);
        assert!(map.relief[(50, 46)] > 0.6);

        // What was read can be written down and read back
        let copy = Scenario::from_yaml(&map.to_yaml()).unwrap();
        assert_eq!(copy.water, map.water);
        assert_eq!(copy.towns, map.towns);
    }

    #[test]
    fn a_map_is_no_finer_than_its_picture() {
        let mut image = island();
        fill(&mut image, (40, 60), (44, 64), DOT);
        fill(&mut image, (150, 30), (158, 38), DOT);
        assert_eq!(
            scenario_from_image(&image, "island", 400)
                .unwrap()
                .grid_size,
            200
        );
        assert_eq!(
            scenario_from_image(&image, "island", 3).unwrap().grid_size,
            40
        );

        let small = RgbaImage::from_pixel(30, 20, SEA);
        assert!(scenario_from_image(&small, "small", 100)
            .unwrap_err()
            .contains("30 by 20"));
    }

    #[test]
    fn a_picture_needs_two_towns() {
        let mut image = island();
        let error = scenario_from_image(&image, "island", 100).unwrap_err();
        assert!(error.contains("0 towns"), "{error}");
        fill(&mut image, (40, 60), (44, 64), DOT);
        let error = scenario_from_image(&image, "island", 100).unwrap_err();
        assert!(error.contains("1 towns"), "{error}");

        // Dots on top of each other are told apart from one another, but not accepted
        fill(&mut image, (46, 60), (50, 64), DOT);
        let error = scenario_from_image(&image, "island", 100).unwrap_err();
        assert!(error.contains("Town 1 and Town 2"), "{error}");
    }

    #[test]
    fn a_town_on_the_edge_is_moved_in() {
        let mut image = RgbaImage::from_pixel(100, 100, GRASS);
        fill(&mut image, (0, 0), (4, 4), DOT);
        fill(&mut image, (95, 50), (100, 54), DOT);
        let map = scenario_from_image(&image, "field", 100).unwrap();
        assert_eq!((map.towns[0].x, map.towns[0].y), (4.0, 4.0));
        assert_eq!((map.towns[1].x, map.towns[1].y), (96.0, 52.0));
    }

    #[test]
    fn maps_are_opened_by_name_or_by_file() {
        assert_eq!(open_map("tokyo", 200).unwrap().name, "tokyo");
        assert!(open_map("atlantis", 200).is_err());
        assert!(open_map("atlantis.png", 200)
            .unwrap_err()
            .to_string()
            .contains("atlantis.png"));
    }
}
