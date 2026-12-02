//! Replay GUI for inspecting PBMA CBOR simulation traces over a timeline.
//!
//! Consumes only `pbma-core`'s normalized snapshot format (`Trace`,
//! `TickSnapshot`) with zero simulation logic inside the GUI.

#![deny(missing_docs)]

mod model;

use std::path::PathBuf;
use std::time::Instant;

use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use egui_plot::{Legend, Line, Plot, PlotPoints, VLine};
use pbma_core::{TickSnapshot, Trace, read_trace_cbor_file};

use crate::model::{
    GridLayer, TraceTelemetry, cell_color, cell_scalar, layer_bounds, species_color,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TelemetryTab {
    Populations,
    Biodiversity,
    Atmosphere,
}

struct ReplayApp {
    trace_path_input: String,
    trace: Option<Trace>,
    telemetry: TraceTelemetry,
    status_message: String,
    tick_idx: usize,
    playing: bool,
    ticks_per_sec: f32,
    last_step_at: Instant,
    layer: GridLayer,
    selected_cell: Option<(u32, u32)>,
    telemetry_tab: TelemetryTab,
}

impl ReplayApp {
    fn new(initial_path: Option<PathBuf>) -> Self {
        let mut app = Self {
            trace_path_input: initial_path
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_default(),
            trace: None,
            telemetry: TraceTelemetry::default(),
            status_message: String::from("Provide a .cbor trace file path and click Load."),
            tick_idx: 0,
            playing: false,
            ticks_per_sec: 4.0,
            last_step_at: Instant::now(),
            layer: GridLayer::DominantSpecies,
            selected_cell: Some((0, 0)),
            telemetry_tab: TelemetryTab::Populations,
        };
        if let Some(path) = initial_path {
            app.load_path(&path);
        }
        app
    }

    fn load_path(&mut self, path: &std::path::Path) {
        match read_trace_cbor_file(path) {
            Ok(trace) => {
                let tick_count = trace.ticks.len();
                let w = trace.header.width;
                let h = trace.header.height;
                self.telemetry = TraceTelemetry::from_trace(&trace);
                self.trace = Some(trace);
                self.tick_idx = 0;
                self.playing = false;
                self.selected_cell = Some((0, 0));
                self.layer = GridLayer::DominantSpecies;
                self.status_message =
                    format!("Loaded {} ({w}x{h}, {tick_count} ticks)", path.display());
            }
            Err(err) => {
                self.status_message = format!("Failed to load {}: {err}", path.display());
            }
        }
    }

    fn current_snapshot(&self) -> Option<&TickSnapshot> {
        self.trace.as_ref()?.ticks.get(self.tick_idx)
    }

    fn advance_playback(&mut self, ctx: &egui::Context) {
        let Some(trace) = &self.trace else {
            self.playing = false;
            return;
        };
        if !self.playing || trace.ticks.is_empty() {
            return;
        }
        let interval = 1.0 / self.ticks_per_sec.max(0.25);
        if self.last_step_at.elapsed().as_secs_f32() >= interval {
            if self.tick_idx + 1 < trace.ticks.len() {
                self.tick_idx += 1;
            } else {
                self.playing = false;
            }
            self.last_step_at = Instant::now();
        }
        ctx.request_repaint();
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let Some(trace) = &self.trace else {
            return;
        };
        if ctx.wants_keyboard_input() || trace.ticks.is_empty() {
            return;
        }
        ctx.input(|i| {
            if i.key_pressed(egui::Key::Space) {
                self.playing = !self.playing;
                self.last_step_at = Instant::now();
            }
            if i.key_pressed(egui::Key::ArrowLeft) && self.tick_idx > 0 {
                self.playing = false;
                self.tick_idx -= 1;
            }
            if i.key_pressed(egui::Key::ArrowRight) && self.tick_idx + 1 < trace.ticks.len() {
                self.playing = false;
                self.tick_idx += 1;
            }
        });
    }

    fn render_top_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label("CBOR Trace:");
            let resp = ui.add(
                egui::TextEdit::singleline(&mut self.trace_path_input)
                    .desired_width(360.0)
                    .hint_text("path/to/trace.cbor"),
            );
            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if ui.button("Load").clicked() || enter {
                let p = PathBuf::from(self.trace_path_input.trim());
                self.load_path(&p);
            }
            ui.separator();
            ui.label(&self.status_message);
        });

        ui.separator();

        let Some((tick_count, max_idx, cur_tick)) = self.trace.as_ref().map(|t| {
            (
                t.ticks.len(),
                t.ticks.len().saturating_sub(1),
                t.ticks.get(self.tick_idx).map_or(0, |s| s.tick),
            )
        }) else {
            return;
        };

        ui.horizontal(|ui| {
            if ui.button("|<").clicked() {
                self.playing = false;
                self.tick_idx = 0;
            }
            if ui.button("<").clicked() && self.tick_idx > 0 {
                self.playing = false;
                self.tick_idx -= 1;
            }
            let play_label = if self.playing { "Pause" } else { "Play" };
            if ui.button(play_label).clicked() && tick_count > 0 {
                if !self.playing && self.tick_idx >= max_idx {
                    self.tick_idx = 0;
                }
                self.playing = !self.playing;
                self.last_step_at = Instant::now();
            }
            if ui.button(">").clicked() && self.tick_idx < max_idx {
                self.playing = false;
                self.tick_idx += 1;
            }
            if ui.button(">|").clicked() {
                self.playing = false;
                self.tick_idx = max_idx;
            }

            ui.add(
                egui::Slider::new(&mut self.tick_idx, 0..=max_idx).text(format!("tick {cur_tick}")),
            );

            ui.label("Speed:");
            ui.add(
                egui::DragValue::new(&mut self.ticks_per_sec)
                    .range(0.5..=60.0)
                    .speed(0.5)
                    .suffix(" t/s"),
            );

            ui.separator();
            self.render_layer_selector(ui);
        });
    }

    fn render_layer_selector(&mut self, ui: &mut egui::Ui) {
        let Some(trace) = &self.trace else {
            return;
        };
        let label = match &self.layer {
            GridLayer::DominantSpecies => "Dominant Species".to_string(),
            GridLayer::TotalPopulation => "Total Population".to_string(),
            GridLayer::Species(name) => format!("Species: {name}"),
            GridLayer::Temperature => "Temperature (K)".to_string(),
            GridLayer::Light => "Light".to_string(),
            GridLayer::Uv => "Surface UV".to_string(),
            GridLayer::Gas(idx) => {
                let sym = trace
                    .header
                    .gas_symbols
                    .get(*idx)
                    .map_or("?", String::as_str);
                format!("Gas: {sym}")
            }
        };

        egui::ComboBox::from_label("Layer")
            .selected_text(label)
            .show_ui(ui, |ui| {
                ui.selectable_value(
                    &mut self.layer,
                    GridLayer::DominantSpecies,
                    "Dominant Species",
                );
                ui.selectable_value(
                    &mut self.layer,
                    GridLayer::TotalPopulation,
                    "Total Population",
                );
                ui.selectable_value(&mut self.layer, GridLayer::Temperature, "Temperature (K)");
                ui.selectable_value(&mut self.layer, GridLayer::Light, "Light");
                ui.selectable_value(&mut self.layer, GridLayer::Uv, "Surface UV");
                for (gi, sym) in trace.header.gas_symbols.iter().enumerate() {
                    ui.selectable_value(&mut self.layer, GridLayer::Gas(gi), format!("Gas: {sym}"));
                }
                for name in self.telemetry.species_series.keys() {
                    ui.selectable_value(
                        &mut self.layer,
                        GridLayer::Species(name.clone()),
                        format!("Species: {name}"),
                    );
                }
            });
    }

    fn render_grid_canvas(&mut self, ui: &mut egui::Ui) {
        let Some(trace) = &self.trace else {
            ui.centered_and_justified(|ui| {
                ui.label("No CBOR trace loaded.");
            });
            return;
        };
        let Some(snap) = trace.ticks.get(self.tick_idx) else {
            return;
        };
        let w = trace.header.width.max(1);
        let h = trace.header.height.max(1);
        let (min_v, max_v) = layer_bounds(snap, &self.layer);

        let avail = ui.available_size();
        let cell_px = (avail.x / w as f32).min(avail.y / h as f32).max(4.0);
        let board_size = Vec2::new(cell_px * w as f32, cell_px * h as f32);

        let (rect, response) = ui.allocate_exact_size(board_size, Sense::click());
        let painter = ui.painter_at(rect);

        for y in 0..h {
            for x in 0..w {
                let Some(cell) = snap.cell(w, x, y) else {
                    continue;
                };
                let color = cell_color(snap, cell, &self.layer, min_v, max_v);
                let cell_rect = Rect::from_min_size(
                    Pos2::new(
                        rect.min.x + x as f32 * cell_px,
                        rect.min.y + y as f32 * cell_px,
                    ),
                    Vec2::splat(cell_px),
                );
                painter.rect_filled(cell_rect, 0.0, color);
                if cell_px >= 14.0 {
                    painter.rect_stroke(
                        cell_rect,
                        0.0,
                        Stroke::new(0.5_f32, Color32::from_gray(45)),
                        StrokeKind::Inside,
                    );
                }
            }
        }

        if let Some((sx, sy)) = self.selected_cell
            && sx < w
            && sy < h
        {
            let sel_rect = Rect::from_min_size(
                Pos2::new(
                    rect.min.x + sx as f32 * cell_px,
                    rect.min.y + sy as f32 * cell_px,
                ),
                Vec2::splat(cell_px),
            );
            painter.rect_stroke(
                sel_rect,
                0.0,
                Stroke::new(2.0_f32, Color32::WHITE),
                StrokeKind::Inside,
            );
        }

        if response.clicked()
            && let Some(pos) = response.interact_pointer_pos()
        {
            let gx = ((pos.x - rect.min.x) / cell_px).floor() as u32;
            let gy = ((pos.y - rect.min.y) / cell_px).floor() as u32;
            if gx < w && gy < h {
                self.selected_cell = Some((gx, gy));
            }
        }

        if let Some(hover_pos) = response.hover_pos() {
            let hx = ((hover_pos.x - rect.min.x) / cell_px).floor() as u32;
            let hy = ((hover_pos.y - rect.min.y) / cell_px).floor() as u32;
            if let Some(cell) = snap.cell(w, hx, hy) {
                let val = cell_scalar(snap, cell, &self.layer);
                response.on_hover_text(format!(
                    "({hx}, {hy}) val={val:.3} T={:.2}K L={:.2}",
                    cell.temperature_k, cell.light
                ));
            }
        }
    }

    fn render_inspector(&self, ui: &mut egui::Ui) {
        let Some(trace) = &self.trace else {
            return;
        };
        let Some(snap) = self.current_snapshot() else {
            return;
        };

        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.heading("Tick Summary");
            let (alpha, gamma, beta) = snap.diversity_metrics();
            let (mean_t, min_t, max_t) = snap.temperature_stats();
            ui.label(format!(
                "Grid: {}x{} ({:?})",
                trace.header.width, trace.header.height, trace.header.topology
            ));
            ui.label(format!("Tick: {}", snap.tick));
            ui.label(format!("Total pop: {:.2}", snap.total_population()));
            ui.label(format!(
                "Diversity: alpha={alpha:.2}, gamma={gamma}, beta={beta:.2}"
            ));
            ui.label(format!(
                "Temp (K): mean={mean_t:.2} [{min_t:.2}, {max_t:.2}]"
            ));

            ui.separator();
            ui.heading("Species");
            let totals = snap.species_totals();
            for (idx, sp) in snap.species.iter().enumerate() {
                ui.horizontal(|ui| {
                    let swatch = species_color(idx as u64);
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                    ui.painter().rect_filled(rect, 2.0, swatch);
                    ui.label(format!(
                        "{} (pop={:.2}, spawn={})",
                        sp.name, totals[idx], sp.spawn_tick
                    ));
                });
            }

            ui.separator();
            ui.heading("Selected Cell");
            if let Some((x, y)) = self.selected_cell
                && let Some(cell) = snap.cell(trace.header.width, x, y)
            {
                ui.label(format!("Coords: ({x}, {y})"));
                ui.label(format!("Temperature: {:.2} K", cell.temperature_k));
                ui.label(format!("Light: {:.3} | UV: {:.3}", cell.light, cell.uv));
                for (gi, sym) in trace.header.gas_symbols.iter().enumerate() {
                    if let Some(val) = cell.gases.get(gi) {
                        ui.label(format!("  {sym}: {val:.3}"));
                    }
                }
                ui.label("Populations:");
                if cell.populations.is_empty() {
                    ui.label("  (empty)");
                } else {
                    for pop in &cell.populations {
                        let name = snap
                            .species
                            .get(pop.species_idx as usize)
                            .map_or("?", |s| s.name.as_str());
                        ui.label(format!("  {name}: {:.3}", pop.amount));
                    }
                }
            }
        });
    }

    fn render_telemetry_plots(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.selectable_value(
                &mut self.telemetry_tab,
                TelemetryTab::Populations,
                "Populations",
            );
            ui.selectable_value(
                &mut self.telemetry_tab,
                TelemetryTab::Biodiversity,
                "Biodiversity (a/b/g)",
            );
            ui.selectable_value(
                &mut self.telemetry_tab,
                TelemetryTab::Atmosphere,
                "Atmosphere & Temp",
            );
        });

        let cursor_x = self
            .current_snapshot()
            .map(|s| s.tick as f64)
            .unwrap_or(0.0);

        Plot::new("telemetry_plot")
            .legend(Legend::default())
            .height(180.0)
            .show(ui, |plot_ui| {
                plot_ui.vline(
                    VLine::new(cursor_x)
                        .name("current_tick")
                        .color(Color32::from_rgba_unmultiplied(255, 255, 255, 140)),
                );

                match self.telemetry_tab {
                    TelemetryTab::Populations => {
                        plot_series(
                            plot_ui,
                            "Total Pop",
                            &self.telemetry.ticks,
                            &self.telemetry.total_population,
                            Color32::WHITE,
                        );
                        for (idx, (name, ys)) in self.telemetry.species_series.iter().enumerate() {
                            plot_series(
                                plot_ui,
                                name,
                                &self.telemetry.ticks,
                                ys,
                                species_color(idx as u64),
                            );
                        }
                    }
                    TelemetryTab::Biodiversity => {
                        plot_series(
                            plot_ui,
                            "alpha (occupied)",
                            &self.telemetry.ticks,
                            &self.telemetry.alpha_diversity,
                            Color32::LIGHT_GREEN,
                        );
                        plot_series(
                            plot_ui,
                            "gamma (global)",
                            &self.telemetry.ticks,
                            &self.telemetry.gamma_diversity,
                            Color32::LIGHT_BLUE,
                        );
                        plot_series(
                            plot_ui,
                            "beta (gamma/alpha)",
                            &self.telemetry.ticks,
                            &self.telemetry.beta_diversity,
                            Color32::GOLD,
                        );
                    }
                    TelemetryTab::Atmosphere => {
                        for (idx, (sym, ys)) in self.telemetry.gas_series.iter().enumerate() {
                            plot_series(
                                plot_ui,
                                sym,
                                &self.telemetry.ticks,
                                ys,
                                species_color(idx as u64 + 2),
                            );
                        }
                        plot_series(
                            plot_ui,
                            "Mean Temp (K)",
                            &self.telemetry.ticks,
                            &self.telemetry.mean_temperature,
                            Color32::LIGHT_RED,
                        );
                    }
                }
            });
    }
}

fn plot_series(
    plot_ui: &mut egui_plot::PlotUi<'_>,
    name: &str,
    xs: &[f64],
    ys: &[f64],
    color: Color32,
) {
    let pts: PlotPoints<'_> = xs
        .iter()
        .zip(ys.iter())
        .map(|(&x, &y)| [x, y])
        .collect::<Vec<_>>()
        .into();
    plot_ui.line(Line::new(pts).name(name).color(color));
}

impl eframe::App for ReplayApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_shortcuts(ctx);
        self.advance_playback(ctx);

        egui::TopBottomPanel::top("top_controls").show(ctx, |ui| {
            self.render_top_bar(ui);
        });

        egui::TopBottomPanel::bottom("bottom_telemetry")
            .resizable(true)
            .default_height(225.0)
            .show(ctx, |ui| {
                self.render_telemetry_plots(ui);
            });

        egui::SidePanel::right("inspector")
            .resizable(true)
            .default_width(300.0)
            .show(ctx, |ui| {
                self.render_inspector(ui);
            });

        egui::CentralPanel::default().show(ctx, |ui| {
            self.render_grid_canvas(ui);
        });
    }
}

fn maybe_reexec_with_wslg_display() {
    #[cfg(target_os = "linux")]
    {
        use std::path::Path;
        use std::process::Command;

        if std::env::var_os("PBMA_GUI_REEXEC").is_some() {
            return;
        }
        let has_wayland = std::env::var_os("WAYLAND_DISPLAY").is_some()
            || std::env::var_os("WAYLAND_SOCKET").is_some();
        if has_wayland {
            return;
        }

        let display_val = std::env::var("DISPLAY").ok();
        let is_local_or_unset_display = display_val.as_deref().is_none_or(|d| {
            d.is_empty() || d == ":0" || d == ":0.0" || d.starts_with("localhost:0")
        });
        if !is_local_or_unset_display {
            return;
        }

        let xdg_wayland = std::env::var_os("XDG_RUNTIME_DIR")
            .map(|dir| Path::new(&dir).join("wayland-0"))
            .filter(|p| p.exists());
        let wslg_wayland = Path::new("/mnt/wslg/runtime-dir/wayland-0");
        let wslg_x11 = Path::new("/mnt/wslg/.X11-unix/X0");
        let tmp_x11 = Path::new("/tmp/.X11-unix/X0");

        let mut env_overrides: Vec<(&str, String)> = Vec::new();
        if xdg_wayland.is_some() {
            env_overrides.push(("WAYLAND_DISPLAY", "wayland-0".to_string()));
        } else if wslg_wayland.exists() {
            env_overrides.push(("XDG_RUNTIME_DIR", "/mnt/wslg/runtime-dir".to_string()));
            env_overrides.push(("WAYLAND_DISPLAY", "wayland-0".to_string()));
        } else if display_val.is_none() && (tmp_x11.exists() || wslg_x11.exists()) {
            env_overrides.push(("DISPLAY", ":0".to_string()));
        }

        if env_overrides.is_empty() {
            return;
        }

        if let Ok(exe) = std::env::current_exe() {
            let mut cmd = Command::new(exe);
            cmd.args(std::env::args_os().skip(1));
            cmd.env("PBMA_GUI_REEXEC", "1");
            for (k, v) in env_overrides {
                cmd.env(k, v);
            }
            match cmd.status() {
                Ok(status) => std::process::exit(status.code().unwrap_or(1)),
                Err(err) => eprintln!("warning: failed to re-exec with display env: {err}"),
            }
        }
    }
}

fn main() -> eframe::Result<()> {
    maybe_reexec_with_wslg_display();
    let initial_path = std::env::args_os().nth(1).map(PathBuf::from);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1280.0, 840.0]),
        ..Default::default()
    };
    eframe::run_native(
        "PBMA Trace Replay Inspector",
        options,
        Box::new(|_cc| Ok(Box::new(ReplayApp::new(initial_path)))),
    )
}
