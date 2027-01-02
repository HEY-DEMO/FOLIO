use std::ops::Range;

use super::rich::{RichTextLine, StyledRun};

/// A horizontal span available for text on one visual line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LineRegion {
    pub x_start: f32,
    pub max_width: f32,
}

/// A contiguous slice of one styled run placed at an x offset on a visual line.
#[derive(Clone, Debug, PartialEq)]
pub struct VisualPiece {
    pub run_index: usize,
    /// Byte range inside `RichTextLine::runs[run_index].visible_text`.
    pub range: Range<usize>,
    pub x: f32,
    pub width: f32,
}

/// One visual line after soft wrapping, possibly flowing across several regions.
#[derive(Clone, Debug, PartialEq)]
pub struct VisualLine {
    pub raw_line_index: usize,
    pub x_start: f32,
    pub width: f32,
    pub pieces: Vec<VisualPiece>,
}

/// Computes the horizontal regions left free beside a `Memory` image when it wraps
/// text in Square mode. `x_percent` slides the image from 0 (Left) to 100 (Right)
/// across the free horizontal space. Regions narrower than `min_region_width` are
/// omitted so words don't shatter into tiny fragments.
pub fn square_wrap_regions_min(
    container_width: f32,
    image_width: f32,
    x_percent: u8,
    gutter: f32,
    min_region_width: f32,
) -> Vec<LineRegion> {
    let container = container_width.max(0.0);
    if container <= 0.0 {
        return Vec::new();
    }
    if image_width <= 0.0 {
        return vec![LineRegion {
            x_start: 0.0,
            max_width: container,
        }];
    }
    let w = image_width.min(container);
    let pct = f32::from(x_percent.min(100)) / 100.0;
    let free = (container - w).max(0.0);
    let img_left = free * pct;
    let img_right = img_left + w;
    let min_w = min_region_width.max(1.0);

    let mut regions = Vec::new();
    let left_width = (img_left - gutter).max(0.0);
    if left_width >= min_w {
        regions.push(LineRegion {
            x_start: 0.0,
            max_width: left_width,
        });
    }
    let right_start = img_right + gutter;
    let right_width = (container - right_start).max(0.0);
    if right_width >= min_w {
        regions.push(LineRegion {
            x_start: right_start,
            max_width: right_width,
        });
    }
    regions
}

/// Resize perimeter handle on a `Memory` image card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageResizeHandle {
    Top,
    Bottom,
    Left,
    Right,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

pub const MEMORY_MIN_WIDTH: f32 = 120.0;
pub const MEMORY_MIN_HEIGHT: f32 = 80.0;
pub const MEMORY_MAX_HEIGHT: f32 = 900.0;

/// Computes the target `(width, height)` for horizontal, vertical, or diagonal `Memory` drags.
///
/// - `Left` / `Right` edges adjust width independently while holding `start_h` fixed.
/// - `Top` / `Bottom` edges adjust height independently while holding `start_w` fixed.
/// - Corner handles scale proportionally along the diagonal, preserving `None` height when the
///   image follows natural aspect ratio or scaling `Some(height)` proportionally when custom.
pub fn compute_memory_resize(
    handle: ImageResizeHandle,
    start_w: f32,
    start_h: f32,
    start_has_custom_h: bool,
    dx: f32,
    dy: f32,
    max_w: f32,
) -> (u32, Option<u32>) {
    let min_w = MEMORY_MIN_WIDTH;
    let hi_w = max_w.max(min_w);
    let base_w = start_w.clamp(min_w, hi_w);
    let base_h = start_h.clamp(MEMORY_MIN_HEIGHT, MEMORY_MAX_HEIGHT);

    match handle {
        ImageResizeHandle::Right => {
            let next_w = (base_w + dx).clamp(min_w, hi_w).round() as u32;
            (next_w, Some(base_h.round() as u32))
        }
        ImageResizeHandle::Left => {
            let next_w = (base_w - dx).clamp(min_w, hi_w).round() as u32;
            (next_w, Some(base_h.round() as u32))
        }
        ImageResizeHandle::Bottom => {
            let next_h = (base_h + dy)
                .clamp(MEMORY_MIN_HEIGHT, MEMORY_MAX_HEIGHT)
                .round() as u32;
            (base_w.round() as u32, Some(next_h))
        }
        ImageResizeHandle::Top => {
            let next_h = (base_h - dy)
                .clamp(MEMORY_MIN_HEIGHT, MEMORY_MAX_HEIGHT)
                .round() as u32;
            (base_w.round() as u32, Some(next_h))
        }
        ImageResizeHandle::TopLeft
        | ImageResizeHandle::TopRight
        | ImageResizeHandle::BottomLeft
        | ImageResizeHandle::BottomRight => {
            let sdx = match handle {
                ImageResizeHandle::TopRight | ImageResizeHandle::BottomRight => dx,
                _ => -dx,
            };
            let sdy = match handle {
                ImageResizeHandle::BottomLeft | ImageResizeHandle::BottomRight => dy,
                _ => -dy,
            };
            let denom = (base_w * base_w + base_h * base_h).max(1.0);
            let proj = (sdx * base_w + sdy * base_h) / denom;
            let min_scale = (min_w / base_w).max(MEMORY_MIN_HEIGHT / base_h);
            let max_scale = (hi_w / base_w).min(MEMORY_MAX_HEIGHT / base_h).max(min_scale);
            let scale = (1.0 + proj).clamp(min_scale, max_scale);
            let next_w = (base_w * scale).clamp(min_w, hi_w).round() as u32;
            let next_h = if start_has_custom_h {
                Some(
                    (base_h * scale)
                        .clamp(MEMORY_MIN_HEIGHT, MEMORY_MAX_HEIGHT)
                        .round() as u32,
                )
            } else {
                None
            };
            (next_w, next_h)
        }
    }
}

/// Computes all horizontal regions left free beside a `Memory` image (>= 1px).
pub fn square_wrap_regions(
    container_width: f32,
    image_width: f32,
    x_percent: u8,
    gutter: f32,
) -> Vec<LineRegion> {
    square_wrap_regions_min(container_width, image_width, x_percent, gutter, 1.0)
}

#[derive(Clone, Copy)]
struct Atom {
    run_index: usize,
    byte_start: usize,
    byte_len: usize,
    is_space: bool,
}

struct Layouter<'a> {
    line: &'a RichTextLine,
    wrap_lines_count: usize,
    wrap_regions: &'a [LineRegion],
    full_regions: &'a [LineRegion],
    default_font_size: f32,
    measure: &'a mut dyn FnMut(&StyledRun, &str, f32) -> f32,
    visual_lines: Vec<VisualLine>,
    region_idx: usize,
    cur_x: f32,
    line_x_start: f32,
    pieces: Vec<VisualPiece>,
    region_has_content: bool,
}

impl<'a> Layouter<'a> {
    fn active_regions(&self) -> &'a [LineRegion] {
        if self.visual_lines.len() < self.wrap_lines_count && !self.wrap_regions.is_empty() {
            self.wrap_regions
        } else {
            self.full_regions
        }
    }

    fn region(&self) -> LineRegion {
        self.active_regions()[self.region_idx]
    }

    fn region_end(&self) -> f32 {
        let r = self.region();
        r.x_start + r.max_width
    }

    fn measure_atoms(&mut self, atoms: &[Atom]) -> f32 {
        let mut total = 0.0;
        let mut i = 0;
        while i < atoms.len() {
            let run_index = atoms[i].run_index;
            let mut end = atoms[i].byte_start + atoms[i].byte_len;
            let mut j = i + 1;
            while j < atoms.len() && atoms[j].run_index == run_index && atoms[j].byte_start == end
            {
                end = atoms[j].byte_start + atoms[j].byte_len;
                j += 1;
            }
            let run = &self.line.runs[run_index];
            let size = run.style.font_size.unwrap_or(self.default_font_size);
            total += (self.measure)(run, &run.visible_text[atoms[i].byte_start..end], size);
            i = j;
        }
        total
    }

    fn append_atoms(&mut self, atoms: &[Atom]) {
        let mut i = 0;
        while i < atoms.len() {
            let run_index = atoms[i].run_index;
            let start = atoms[i].byte_start;
            let mut end = start + atoms[i].byte_len;
            let mut j = i + 1;
            while j < atoms.len() && atoms[j].run_index == run_index && atoms[j].byte_start == end
            {
                end = atoms[j].byte_start + atoms[j].byte_len;
                j += 1;
            }
            let run = &self.line.runs[run_index];
            let size = run.style.font_size.unwrap_or(self.default_font_size);
            let w = (self.measure)(run, &run.visible_text[start..end], size);
            let merge_with_last = self.pieces.last().is_some_and(|last| {
                last.run_index == run_index
                    && last.range.end == start
                    && (last.x + last.width - self.cur_x).abs() < 0.01
            });
            if merge_with_last {
                if let Some(last) = self.pieces.last_mut() {
                    last.range.end = end;
                    last.width += w;
                }
            } else {
                self.pieces.push(VisualPiece {
                    run_index,
                    range: start..end,
                    x: self.cur_x,
                    width: w,
                });
            }
            self.cur_x += w;
            i = j;
        }
    }

    fn flush_current_line(&mut self) {
        let pieces = std::mem::take(&mut self.pieces);
        if pieces.is_empty() {
            return;
        }
        let width = pieces
            .last()
            .map(|p| (p.x + p.width - self.line_x_start).max(0.0))
            .unwrap_or(0.0);
        self.visual_lines.push(VisualLine {
            raw_line_index: self.line.raw_line_index,
            x_start: self.line_x_start,
            width,
            pieces,
        });
    }

    fn start_new_line(&mut self) {
        self.flush_current_line();
        self.region_idx = 0;
        let active = self.active_regions();
        self.line_x_start = active[0].x_start;
        self.cur_x = self.line_x_start;
        self.region_has_content = false;
    }

    fn advance_region_or_line(&mut self) {
        let regions_len = self.active_regions().len();
        if self.region_idx + 1 < regions_len {
            self.region_idx += 1;
            self.cur_x = self.active_regions()[self.region_idx].x_start;
            self.region_has_content = false;
        } else {
            self.start_new_line();
        }
    }

    fn hard_break_word(&mut self, word_atoms: &[Atom]) {
        for atom in word_atoms {
            let w = self.measure_atoms(std::slice::from_ref(atom));
            if self.region_has_content && self.cur_x + w > self.region_end() + 0.01 {
                self.advance_region_or_line();
            }
            self.append_atoms(std::slice::from_ref(atom));
            self.region_has_content = true;
        }
    }

    fn place_word(
        &mut self,
        word_atoms: &[Atom],
        word_width: f32,
        space_atoms: &[Atom],
        space_width: f32,
    ) {
        if self.region_has_content {
            if self.cur_x + space_width + word_width <= self.region_end() + 0.01 {
                if !space_atoms.is_empty() {
                    self.append_atoms(space_atoms);
                }
                self.append_atoms(word_atoms);
                return;
            }
            self.advance_region_or_line();
        } else if !space_atoms.is_empty()
            && self.visual_lines.is_empty()
            && self.pieces.is_empty()
            && self.region_idx == 0
        {
            // Preserve leading indentation/spaces at the start of a line.
            if self.cur_x + space_width + word_width <= self.region_end() + 0.01 {
                self.append_atoms(space_atoms);
                self.append_atoms(word_atoms);
                self.region_has_content = true;
                return;
            }
            if self.cur_x + space_width <= self.region_end() + 0.01 {
                self.append_atoms(space_atoms);
                self.region_has_content = true;
                self.advance_region_or_line();
            }
        }

        let found_in_rest = {
            let active = self.active_regions();
            (self.region_idx..active.len())
                .find(|&i| word_width <= active[i].max_width + 0.01)
                .map(|idx| (idx, active[idx].x_start))
        };
        if let Some((idx, x_start)) = found_in_rest {
            self.region_idx = idx;
            self.cur_x = x_start;
            self.append_atoms(word_atoms);
            self.region_has_content = true;
            return;
        }

        if !(self.region_idx == 0 && self.pieces.is_empty()) {
            self.start_new_line();
            let found_on_new = {
                let active = self.active_regions();
                (0..active.len())
                    .find(|&i| word_width <= active[i].max_width + 0.01)
                    .map(|idx| (idx, active[idx].x_start))
            };
            if let Some((idx, x_start)) = found_on_new {
                self.region_idx = idx;
                self.cur_x = x_start;
                self.append_atoms(word_atoms);
                self.region_has_content = true;
                return;
            }
        }
        self.hard_break_word(word_atoms);
    }
}

/// Soft-wraps one parsed line across `wrap_regions` for its first `wrap_lines_count`
/// visual lines, then expands to `full_regions` below the wrapped height.
pub fn wrap_line_with_schedule(
    line: &RichTextLine,
    wrap_lines_count: usize,
    wrap_regions: &[LineRegion],
    full_regions: &[LineRegion],
    default_font_size: f32,
    measure: &mut dyn FnMut(&StyledRun, &str, f32) -> f32,
) -> Vec<VisualLine> {
    let fallback = [LineRegion {
        x_start: 0.0,
        max_width: f32::INFINITY,
    }];
    let full = if full_regions.is_empty() {
        &fallback[..]
    } else {
        full_regions
    };
    let wrap = if wrap_regions.is_empty() {
        full
    } else {
        wrap_regions
    };
    let first_region_x = if wrap_lines_count > 0 && !wrap_regions.is_empty() {
        wrap[0].x_start
    } else {
        full[0].x_start
    };

    let mut atoms: Vec<Atom> = Vec::new();
    for (run_index, run) in line.runs.iter().enumerate() {
        for (byte_idx, ch) in run.visible_text.char_indices() {
            atoms.push(Atom {
                run_index,
                byte_start: byte_idx,
                byte_len: ch.len_utf8(),
                is_space: ch.is_whitespace(),
            });
        }
    }
    if atoms.is_empty() {
        return vec![VisualLine {
            raw_line_index: line.raw_line_index,
            x_start: first_region_x,
            width: 0.0,
            pieces: Vec::new(),
        }];
    }

    let mut layouter = Layouter {
        line,
        wrap_lines_count,
        wrap_regions: wrap,
        full_regions: full,
        default_font_size,
        measure,
        visual_lines: Vec::new(),
        region_idx: 0,
        cur_x: first_region_x,
        line_x_start: first_region_x,
        pieces: Vec::new(),
        region_has_content: false,
    };

    let mut i = 0;
    let mut pending_space: Vec<Atom> = Vec::new();
    while i < atoms.len() {
        if atoms[i].is_space {
            pending_space.push(atoms[i]);
            i += 1;
            continue;
        }
        let start = i;
        while i < atoms.len() && !atoms[i].is_space {
            i += 1;
        }
        let word_atoms = &atoms[start..i];
        let word_width = layouter.measure_atoms(word_atoms);
        let space_width = if pending_space.is_empty() {
            0.0
        } else {
            layouter.measure_atoms(&pending_space)
        };
        let space_atoms = pending_space.as_slice();
        layouter.place_word(word_atoms, word_width, space_atoms, space_width);
        pending_space.clear();
    }

    // Keep trailing spaces (and space-only lines) on the current visual line so the
    // cursor visibly advances across every typed space without wrapping early, while
    // bounding them to `region_end` during Square wrap so they never bleed behind an image.
    if !pending_space.is_empty() {
        let in_square_wrap =
            layouter.visual_lines.len() < layouter.wrap_lines_count && !layouter.wrap_regions.is_empty();
        if in_square_wrap {
            for atom in &pending_space {
                let w = layouter.measure_atoms(std::slice::from_ref(atom));
                if layouter.cur_x + w <= layouter.region_end() + 0.01 {
                    layouter.append_atoms(std::slice::from_ref(atom));
                } else {
                    break;
                }
            }
        } else {
            layouter.append_atoms(&pending_space);
        }
    }

    layouter.flush_current_line();
    let mut result = layouter.visual_lines;
    if result.is_empty() {
        result.push(VisualLine {
            raw_line_index: line.raw_line_index,
            x_start: first_region_x,
            width: 0.0,
            pieces: Vec::new(),
        });
    }
    result
}

/// Soft-wraps one parsed line into visual lines that fit the given horizontal regions.
/// Words break at whitespace when possible and hard-break between characters when a word
/// is wider than every region. Each run is measured at its own `font-size`.
pub fn wrap_line_with_regions(
    line: &RichTextLine,
    regions: &[LineRegion],
    default_font_size: f32,
    measure: &mut dyn FnMut(&str, f32) -> f32,
) -> Vec<VisualLine> {
    wrap_line_with_schedule(
        line,
        usize::MAX,
        regions,
        regions,
        default_font_size,
        &mut |_, text, size| measure(text, size),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::markdown::rich::{DocBlock, parse_rich_blocks};

    fn rich_line(md: &str) -> RichTextLine {
        match parse_rich_blocks(md).into_iter().next().unwrap() {
            DocBlock::Text { lines, .. } => lines[0].clone(),
            other => panic!("expected text block, got {other:?}"),
        }
    }

    fn line_text(line: &RichTextLine, visual: &VisualLine) -> String {
        visual
            .pieces
            .iter()
            .map(|p| &line.runs[p.run_index].visible_text[p.range.clone()])
            .collect()
    }

    #[test]
    fn square_wrap_regions_cover_remaining_sides_and_break_full_width() {
        assert_eq!(
            square_wrap_regions(800.0, 300.0, 0, 12.0),
            vec![LineRegion {
                x_start: 312.0,
                max_width: 488.0
            }]
        );
        assert_eq!(
            square_wrap_regions(800.0, 300.0, 100, 12.0),
            vec![LineRegion {
                x_start: 0.0,
                max_width: 488.0
            }]
        );
        assert_eq!(
            square_wrap_regions(800.0, 300.0, 25, 12.0),
            vec![
                LineRegion {
                    x_start: 0.0,
                    max_width: 113.0
                },
                LineRegion {
                    x_start: 437.0,
                    max_width: 363.0
                },
            ]
        );
        assert!(square_wrap_regions(800.0, 900.0, 50, 12.0).is_empty());
        assert_eq!(
            square_wrap_regions(800.0, 0.0, 50, 12.0),
            vec![LineRegion {
                x_start: 0.0,
                max_width: 800.0
            }]
        );
    }

    #[test]
    fn soft_wraps_words_to_width_and_hard_breaks_long_words() {
        let line = rich_line("one two three four");
        let regions = [LineRegion {
            x_start: 0.0,
            max_width: 90.0,
        }];
        let mut measure = |text: &str, size: f32| text.chars().count() as f32 * size;
        let visual = wrap_line_with_regions(&line, &regions, 10.0, &mut measure);
        let texts: Vec<String> = visual.iter().map(|v| line_text(&line, v)).collect();
        assert_eq!(texts, vec!["one two", "three", "four"]);
        assert_eq!(visual[0].x_start, 0.0);
        assert_eq!(visual[0].width, 70.0);
        assert_eq!(visual[1].width, 50.0);
        assert_eq!(visual[1].pieces[0].range.start, 8);

        let long = rich_line("abcdefghijkl");
        let mut measure = |text: &str, _size: f32| text.chars().count() as f32 * 10.0;
        let visual = wrap_line_with_regions(&long, &regions, 10.0, &mut measure);
        let texts: Vec<String> = visual.iter().map(|v| line_text(&long, v)).collect();
        assert_eq!(texts, vec!["abcdefghi", "jkl"]);
    }

    #[test]
    fn flows_text_across_square_wrap_regions_before_starting_a_new_line() {
        let line = rich_line("aa bb cc dd ee");
        let regions = [
            LineRegion {
                x_start: 0.0,
                max_width: 60.0,
            },
            LineRegion {
                x_start: 100.0,
                max_width: 70.0,
            },
        ];
        let mut measure = |text: &str, _size: f32| text.chars().count() as f32 * 10.0;
        let visual = wrap_line_with_regions(&line, &regions, 10.0, &mut measure);

        assert_eq!(visual.len(), 2);
        assert_eq!(line_text(&line, &visual[0]), "aa bbcc dd");
        let placed: Vec<(&str, f32)> = visual[0]
            .pieces
            .iter()
            .map(|p| {
                (
                    &line.runs[p.run_index].visible_text[p.range.clone()],
                    p.x,
                )
            })
            .collect();
        assert_eq!(placed, vec![("aa bb", 0.0), ("cc dd", 100.0)]);
        assert_eq!(visual[0].width, 150.0);
        assert_eq!(line_text(&line, &visual[1]), "ee");
        assert_eq!(visual[1].x_start, 0.0);
    }

    #[test]
    fn measures_each_run_at_its_own_font_size() {
        let line = rich_line("hi <span style=\"font-size:20px\">big</span> end");
        let regions = [LineRegion {
            x_start: 0.0,
            max_width: 100.0,
        }];
        let mut seen_sizes: Vec<f32> = Vec::new();
        let mut measure = |text: &str, size: f32| {
            seen_sizes.push(size);
            text.chars().count() as f32 * size
        };
        let visual = wrap_line_with_regions(&line, &regions, 10.0, &mut measure);
        let texts: Vec<String> = visual.iter().map(|v| line_text(&line, v)).collect();
        assert_eq!(texts, vec!["hi big", "end"]);
        assert!(seen_sizes.contains(&20.0));
        assert!(seen_sizes.contains(&10.0));
    }

    #[test]
    fn wrap_line_with_schedule_transitions_from_square_side_to_full_width_and_skips_narrow_gaps() {
        // With container=800, img=360 at 25% -> free=440 -> img_left=110 -> left gap=96 (<140), right=316 (>=140)
        let regions = square_wrap_regions_min(800.0, 360.0, 25, 14.0, 140.0);
        assert_eq!(regions.len(), 1);
        assert_eq!(regions[0].x_start, 484.0);
        assert_eq!(regions[0].max_width, 316.0);

        let line = rich_line("one two three four five six seven");
        let full = [LineRegion {
            x_start: 0.0,
            max_width: 300.0,
        }];
        let wrap = [LineRegion {
            x_start: 180.0,
            max_width: 120.0,
        }];
        let mut measure = |_run: &crate::core::markdown::rich::StyledRun, text: &str, _sz: f32| {
            text.chars().count() as f32 * 10.0
        };
        let visual = wrap_line_with_schedule(&line, 2, &wrap, &full, 10.0, &mut measure);
        assert_eq!(visual[0].x_start, 180.0);
        assert_eq!(visual[1].x_start, 180.0);
        assert!(visual.len() >= 3);
        assert_eq!(visual[2].x_start, 0.0);
        assert!(visual[2].width > 120.0);
    }

    #[test]
    fn compute_memory_resize_supports_horizontal_vertical_and_diagonal_handles() {
        // Horizontal right edge changes width while keeping height fixed.
        assert_eq!(
            compute_memory_resize(ImageResizeHandle::Right, 300.0, 200.0, false, 60.0, 45.0, 720.0),
            (360, Some(200))
        );
        // Horizontal left edge shrinks/grows width oppositely.
        assert_eq!(
            compute_memory_resize(ImageResizeHandle::Left, 300.0, 200.0, true, -50.0, 20.0, 720.0),
            (350, Some(200))
        );
        // Vertical bottom edge changes height independently while keeping width fixed.
        assert_eq!(
            compute_memory_resize(ImageResizeHandle::Bottom, 300.0, 200.0, false, 40.0, 120.0, 720.0),
            (300, Some(320))
        );
        // Vertical top edge shrinks/grows height upward and clamps to min 80.
        assert_eq!(
            compute_memory_resize(ImageResizeHandle::Top, 300.0, 150.0, false, 0.0, 120.0, 720.0),
            (300, Some(80))
        );
        // Diagonal bottom-right scales proportionally keeping natural aspect when no custom height yet.
        assert_eq!(
            compute_memory_resize(
                ImageResizeHandle::BottomRight,
                300.0,
                200.0,
                false,
                150.0,
                100.0,
                720.0
            ),
            (450, None)
        );
        // Diagonal top-left scales proportionally AND preserves custom height ratio when already stretched.
        assert_eq!(
            compute_memory_resize(
                ImageResizeHandle::TopLeft,
                300.0,
                200.0,
                true,
                -150.0,
                -100.0,
                720.0
            ),
            (450, Some(300))
        );
    }

    #[test]
    fn preserves_trailing_leading_and_space_only_lines_for_cursor_placement() {
        let regions = [LineRegion {
            x_start: 0.0,
            max_width: 200.0,
        }];
        let mut measure = |text: &str, size: f32| text.chars().count() as f32 * size;

        // Trailing spaces advance visual width without wrapping prematurely.
        let trailing = rich_line("hi   ");
        let vis_trailing = wrap_line_with_regions(&trailing, &regions, 10.0, &mut measure);
        assert_eq!(vis_trailing.len(), 1);
        assert_eq!(line_text(&trailing, &vis_trailing[0]), "hi   ");
        assert_eq!(vis_trailing[0].width, 50.0);

        // Leading spaces at the start of a line stay intact.
        let leading = rich_line("  hi");
        let vis_leading = wrap_line_with_regions(&leading, &regions, 10.0, &mut measure);
        assert_eq!(vis_leading.len(), 1);
        assert_eq!(line_text(&leading, &vis_leading[0]), "  hi");
        assert_eq!(vis_leading[0].width, 40.0);

        // Space-only lines preserve their spaces and width.
        let spaces_only = rich_line("   ");
        let vis_spaces = wrap_line_with_regions(&spaces_only, &regions, 10.0, &mut measure);
        assert_eq!(vis_spaces.len(), 1);
        assert_eq!(line_text(&spaces_only, &vis_spaces[0]), "   ");
        assert_eq!(vis_spaces[0].width, 30.0);
    }

    #[test]
    fn square_wrap_keeps_all_pieces_and_trailing_spaces_outside_image_bounds() {
        let container_w = 640.0;
        let card_w = 242.0; // e.g., 240px image + 2px border
        let gutter = 14.0;
        let line = rich_line("alpha beta gamma               ");
        let mut measure = |_run: &crate::core::markdown::rich::StyledRun, text: &str, _sz: f32| {
            text.chars().count() as f32 * 10.0
        };
        let full = [LineRegion {
            x_start: 0.0,
            max_width: container_w,
        }];

        for pct in [0u8, 25, 50, 75, 100] {
            let regions = square_wrap_regions_min(container_w, card_w, pct, gutter, 140.0);
            let free = (container_w - card_w).max(0.0);
            let img_left = free * f32::from(pct) / 100.0;
            let img_right = img_left + card_w;
            let visual = wrap_line_with_schedule(&line, 3, &regions, &full, 10.0, &mut measure);
            for (vl_idx, vl) in visual.iter().enumerate() {
                if vl_idx < 3 && !regions.is_empty() {
                    for p in &vl.pieces {
                        let p_left = p.x;
                        let p_right = p.x + p.width;
                        assert!(
                            p_right <= img_left + 0.01 || p_left >= img_right - 0.01,
                            "pct={pct} vl={vl_idx}: piece ({p_left}..{p_right}) overlaps image ({img_left}..{img_right})"
                        );
                    }
                }
            }
        }
    }
}
