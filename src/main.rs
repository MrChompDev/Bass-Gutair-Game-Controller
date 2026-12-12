use anyhow::{Context, Result, bail};
use bass_loaded::audio::input_device_names;
use bass_loaded::config::{Profile, Settings};
use bass_loaded::midi::input_port_names;
use bass_loaded::music::STANDARD_BASS;
use bass_loaded::runtime::{HubHandle, HubRuntime, UiCommand};
use eframe::egui::{self, Color32, RichText, Vec2};
use std::path::PathBuf;
use std::time::Duration;

#[derive(Debug, Default)]
struct Args {
    settings: PathBuf,
    profile: Option<PathBuf>,
    no_ui: bool,
    dry_run: bool,
    validate: bool,
    list_devices: bool,
    list_midi_devices: bool,
}

fn parse_args() -> Result<Args> {
    let mut args = Args {
        settings: PathBuf::from("config/settings.json"),
        ..Args::default()
    };
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--settings" => {
                args.settings = PathBuf::from(it.next().context("--settings needs a path")?)
            }
            "--profile" => {
                args.profile = Some(PathBuf::from(it.next().context("--profile needs a path")?))
            }
            "--no-ui" => args.no_ui = true,
            "--dry-run" => args.dry_run = true,
            "--validate" => args.validate = true,
            "--list-devices" => args.list_devices = true,
            "--list-midi-devices" => args.list_midi_devices = true,
            "--help" | "-h" => {
                println!(
                    "Bass-Loaded\n\n  --settings PATH\n  --profile PATH\n  --no-ui\n  --dry-run\n  --validate\n  --list-devices\n  --list-midi-devices"
                );
                std::process::exit(0);
            }
            other => bail!("unknown argument '{other}' (use --help)"),
        }
    }
    Ok(args)
}

fn load_settings(path: &PathBuf) -> Result<Settings> {
    if path.exists() {
        Settings::load(path)
    } else {
        Ok(Settings::default())
    }
}

fn load_profile(settings: &Settings, override_path: Option<&PathBuf>) -> Result<Profile> {
    let path = override_path
        .cloned()
        .unwrap_or_else(|| settings.profile.clone());
    Profile::load(path)
}

fn main() -> Result<()> {
    env_logger::init();
    let args = parse_args()?;
    let settings = load_settings(&args.settings)?;
    if args.list_devices {
        for name in input_device_names()? {
            println!("{name}");
        }
        return Ok(());
    }
    if args.list_midi_devices {
        for name in input_port_names()? {
            println!("{name}");
        }
        return Ok(());
    }
    let profile = load_profile(&settings, args.profile.as_ref())?;
    if args.validate {
        settings.validate()?;
        println!("settings and profile '{}' are valid", profile.name);
        return Ok(());
    }

    if args.no_ui {
        let (runtime, handle) = HubRuntime::new(settings, profile, args.dry_run)?;
        ctrlc::set_handler(move || handle.stop()).context("installing Ctrl+C handler")?;
        runtime.run();
        return Ok(());
    }

    let (runtime, handle) = HubRuntime::new(settings, profile, args.dry_run)?;
    let worker = std::thread::spawn(move || runtime.run());
    let app = BassApp::new(handle.clone());
    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size(Vec2::new(1280.0, 900.0)),
        ..Default::default()
    };
    eframe::run_native(
        "Bass-Loaded",
        native_options,
        Box::new(move |_cc| {
            Ok::<Box<dyn eframe::App>, Box<dyn std::error::Error + Send + Sync>>(Box::new(app))
        }),
    )
    .map_err(|error| anyhow::anyhow!(error.to_string()))?;
    handle.stop();
    let _ = worker.join();
    Ok(())
}

struct BassApp {
    handle: HubHandle,
    profile_names: Vec<String>,
    selected_profile_index: usize,
}

impl BassApp {
    fn new(handle: HubHandle) -> Self {
        Self {
            handle,
            profile_names: vec![
                "default".into(),
                "deadlock_kelvin".into(),
                "cs2".into(),
                "tf2".into(),
                "minecraft".into(),
                "marvel_rivals".into(),
                "the_finals".into(),
            ],
            selected_profile_index: 0,
        }
    }

    fn profile_path(&self) -> PathBuf {
        PathBuf::from("config/profiles").join(format!(
            "{}.json",
            self.profile_names[self.selected_profile_index]
        ))
    }
}

impl eframe::App for BassApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let snapshot = self.handle.snapshot();
        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Bass-Loaded");
                ui.separator();
                egui::ComboBox::from_label("Profile")
                    .selected_text(&self.profile_names[self.selected_profile_index])
                    .show_ui(ui, |ui| {
                        for (index, name) in self.profile_names.iter().enumerate() {
                            if ui
                                .selectable_label(self.selected_profile_index == index, name)
                                .clicked()
                            {
                                self.selected_profile_index = index;
                                self.handle
                                    .send(UiCommand::LoadProfile(self.profile_path()));
                            }
                        }
                    });
                if ui.button("Stop / quit").clicked() {
                    self.handle.stop();
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            if snapshot.input_status.starts_with("unavailable") {
                egui::Frame::new()
                    .fill(Color32::from_rgb(180, 40, 40))
                    .inner_margin(12.0)
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new("⚠ INPUT INJECTION UNAVAILABLE")
                                .strong()
                                .size(18.0)
                                .color(Color32::WHITE),
                        );
                        ui.label(
                            RichText::new(
                                "Keys and mouse will NOT reach Minecraft or other games.\n\
                                Your Wayland compositor does not allow synthetic input.\n\
                                Solutions: (1) Run in an X11 session, or (2) Use a wlroots-based compositor (Sway, Hyprland) that supports virtual keyboard/pointer protocols.",
                            )
                            .color(Color32::WHITE),
                        );
                    });
                ui.add_space(8.0);
            }

            ui.heading("Live note");
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(snapshot.note.map_or_else(|| "-".into(), |n| n.to_string()))
                        .size(42.0)
                        .strong(),
                );
                ui.label(format!("{:.1} Hz", snapshot.frequency_hz.unwrap_or(0.0)));
                ui.label(format!("{:+.1} cents", snapshot.cents));
                ui.label(format!("confidence {:.2}", snapshot.confidence));
            });
            ui.label(format!("Action: {}", snapshot.last_action));
            if let Some(note) = snapshot.note {
                let positions = note
                    .positions(24)
                    .iter()
                    .map(|position| {
                        format!("{} string · fret {}", position.string.name, position.fret)
                    })
                    .collect::<Vec<_>>()
                    .join("  |  ");
                ui.label(RichText::new(format!("Playable at: {positions}")).strong());
            }

            ui.separator();
            ui.heading("Fretboard — click any note to preview its mapping");
            egui::Grid::new("fretboard").num_columns(26).show(ui, |ui| {
                ui.label("string \\ fret");
                for fret in 0..=24 {
                    ui.label(fret.to_string());
                }
                ui.end_row();
                for string in STANDARD_BASS {
                    ui.label(format!("{} string", string.name));
                    for fret in 0..=24 {
                        if let Some(note) = string.note_at(fret) {
                            let active = snapshot.note == Some(note) && snapshot.note_active;
                            let text = if active {
                                RichText::new(note.to_string())
                                    .color(Color32::YELLOW)
                                    .strong()
                            } else {
                                RichText::new(note.to_string())
                            };
                            if ui.selectable_label(active, text).clicked() {
                                self.handle.send(UiCommand::PreviewNote(note));
                            }
                        } else {
                            ui.label("-");
                        }
                    }
                    ui.end_row();
                }
            });

            ui.separator();
            egui::CollapsingHeader::new("Active profile mappings").show(ui, |ui| {
                egui::Grid::new("mapping_table")
                    .striped(true)
                    .show(ui, |ui| {
                        ui.strong("Note");
                        ui.strong("Input");
                        ui.strong("Behavior");
                        ui.strong("Label");
                        ui.end_row();
                        for mapping in &snapshot.mappings {
                            ui.label(mapping.note.to_string());
                            ui.label(&mapping.key);
                            ui.label(format!("{:?}", mapping.action));
                            ui.label(&mapping.label);
                            ui.end_row();
                        }
                    });
            });
            egui::CollapsingHeader::new("Chromatic note directory (E1–G4)").show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(240.0)
                    .show(ui, |ui| {
                        egui::Grid::new("note_directory")
                            .striped(true)
                            .show(ui, |ui| {
                                for midi in 28..=67 {
                                    let note = bass_loaded::Note::new(midi);
                                    let positions = note
                                        .positions(24)
                                        .iter()
                                        .map(|position| {
                                            format!("{} / {}", position.string.name, position.fret)
                                        })
                                        .collect::<Vec<_>>()
                                        .join(", ");
                                    ui.label(note.to_string());
                                    ui.label(format!("{:.2} Hz", note.frequency()));
                                    ui.label(positions);
                                    ui.end_row();
                                }
                            });
                    });
            });

            ui.separator();
            ui.horizontal(|ui| {
                ui.label(format!("Audio: {}", snapshot.audio_status));
                ui.label(format!("MIDI: {}", snapshot.midi_status));
                let input_color = if snapshot.input_status.starts_with("unavailable") {
                    Color32::RED
                } else if snapshot.input_status == "enabled" {
                    Color32::GREEN
                } else {
                    Color32::GRAY
                };
                ui.colored_label(input_color, format!("Input: {}", snapshot.input_status));
                ui.label(format!("Mascot: {}", snapshot.mascot_status));
            });
            ui.label(format!(
                "Pedals: kick {} | hi-hat {}",
                if snapshot.kick_active {
                    "PRESSED"
                } else {
                    "released"
                },
                if snapshot.hihat_active {
                    "PRESSED"
                } else {
                    "released"
                }
            ));
            ui.label(format!(
                "Latency avg: {:.1} ms | G0 pass: {}",
                snapshot.latency.avg_ms.unwrap_or(0.0),
                snapshot.latency.g0_pass_avg_100ms
            ));
            ui.label(format!("Recent notes: {:?}", snapshot.recent_notes));
        });

        ctx.request_repaint_after(Duration::from_millis(100));
    }
}
