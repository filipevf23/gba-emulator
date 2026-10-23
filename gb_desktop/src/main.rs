use eframe::egui;
use egui::IconData;
use rfd::FileDialog;
use std::fs;
use gb_core::GBC;
use std::time::{Instant, Duration};

const GB_WIDTH: f32 = 160.0;
const GB_HEIGHT: f32 = 144.0;
const SCALE: f32 = 3.0;
const GB_FPS: f64 = 59.7275; 
const TIME_PER_FRAME: Duration = Duration::from_micros((1_000_000.0 / GB_FPS) as u64);

fn main() -> eframe::Result<()> {
    let width = GB_WIDTH * SCALE;
    let height = GB_HEIGHT * SCALE;
    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([width, height]) // Tamanho da área útil (sem contar a barra de título)
            .with_resizable(false)            // (Opcional) Trava o redimensionamento
            .with_drag_and_drop(true)
            .with_icon(load_icon()),          // (Opcional) Ícone da janela (veja abaixo)
        ..Default::default()
    };
    eframe::run_native("GameBoy Color", native_options, Box::new(|cc| Box::new(MyEguiApp::new(cc))))
}

struct MyEguiApp {
    picked_file: String,
    file_loaded: bool,
    playing: bool,
    gbc: GBC,

    // Time
    t0: Instant,
    dt: Duration,
}

impl MyEguiApp {
    fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        Self {
            picked_file: String::new(),
            file_loaded: false,
            playing: false,
            gbc: GBC::new(),
            t0: Instant::now(),
            dt: Duration::ZERO,
        }
    }
}

impl eframe::App for MyEguiApp {
   fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ctx, |ui| {
            if !self.playing {

                // Drag and Drop
                if let Some(dropped_file) = ctx.input(|i| i.raw.dropped_files.first().cloned()) {
                    if let Some(path) = dropped_file.path {
                        self.picked_file = path.display().to_string();
                        if let Ok(content) = fs::read(path) {
                            if content.len() > 0 {
                                self.gbc.load_rom(content);
                                self.file_loaded = true;
                            }
                        }
                    }
                }

                // File Dialog
                if ui.button("Load ROM").clicked() {
                    let file = FileDialog::new()
                            .set_directory("GAMES/")
                            .pick_file();
                    
                    if let Some(path) = file {
                        self.picked_file = path.display().to_string();
                        if let Ok(content) = fs::read(path) {
                            if content.len() > 0 {
                                self.gbc.load_rom(content);
                                self.file_loaded = true;
                            }
                        }
                    }
                }
                // Loaded ROM or Empty
                ui.label(format!("Rom Loaded: {}", self.picked_file));
                if self.file_loaded {
                    if ui.button("Play").clicked() {
                        self.playing = true;
                    }
                }
                
            } else {

                let now = Instant::now();
                self.dt += now - self.t0;
                self.t0 = now;

                // CPU Clock
                while self.dt >= TIME_PER_FRAME {
                    self.gbc.next_frame();
                    self.dt -= TIME_PER_FRAME;
                }

                // PPU 
                ctx.request_repaint();
            }
        });
   }
}

fn load_icon() -> IconData {
    let (icon_rgba, icon_width, icon_height) = {
        let image = image::load_from_memory(include_bytes!("../../static/gameboy-icon.png"))
            .expect("Falha ao abrir imagem do ícone")
            .into_rgba8();
        let (width, height) = image.dimensions();
        let rgba = image.into_raw();
        (rgba, width, height)
    };
    IconData {
        rgba: icon_rgba,
        width: icon_width,
        height: icon_height,
    }
}