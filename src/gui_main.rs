// src/gui_main.rs

pub mod attacks;
pub mod board;
pub mod book;
pub mod epd;
pub mod eval;
pub mod magic;
pub mod movegen;
pub mod nnue;
pub mod san;
pub mod search;
pub mod tt;
pub mod types;
pub mod uci;
pub mod zobrist;

use board::Board;
use eframe::egui;
use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Vec2};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread;
use std::time::Instant;
use types::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameMode {
    HumanVsEngine,
    EngineVsEngine,
    HumanVsHuman,
    Analysis,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoardTheme {
    EmeraldWood,
    MidnightCyber,
    ClassicWalnut,
}

impl BoardTheme {
    pub fn colors(&self) -> (Color32, Color32) {
        match self {
            BoardTheme::EmeraldWood => (
                Color32::from_rgb(236, 243, 240), // Mint Cream Light
                Color32::from_rgb(16, 122, 87),   // Deep Emerald Dark
            ),
            BoardTheme::MidnightCyber => (
                Color32::from_rgb(203, 213, 225), // Slate Light
                Color32::from_rgb(51, 65, 85),    // Midnight Dark
            ),
            BoardTheme::ClassicWalnut => (
                Color32::from_rgb(240, 217, 181), // Warm Cream
                Color32::from_rgb(181, 136, 99),  // Walnut Wood
            ),
        }
    }
}

#[derive(Debug, Clone)]
pub struct MoveHistoryItem {
    pub move_number: u16,
    pub color: Color,
    pub raw_move: Move,
    pub san_move: String,
    pub eval_score: i32,
}

pub struct SearchRequest {
    pub id: u64,
    pub board: Board,
    pub depth: i32,
    pub book_file: String,
    pub game_history: Vec<u64>,
}

pub struct SearchResponse {
    pub id: u64,
    pub best_move: Option<Move>,
    pub score: i32,
    pub nodes: u64,
    pub seldepth: usize,
    pub nps: f64,
    pub pv_san: String,
    pub is_book: bool,
}

pub struct ChessGuiApp {
    board: Board,
    selected_sq: Option<u8>,
    dragged_sq: Option<u8>,
    premove: Option<(u8, u8)>, // Premoved (from_sq, to_sq)
    legal_moves: Vec<Move>,
    moves_for_selected: Vec<Move>,
    last_move: Option<Move>,
    history: Vec<MoveHistoryItem>,
    game_mode: GameMode,
    board_theme: BoardTheme,
    player_color: Color,
    depth: i32,
    eval_score: i32,
    nodes_count: u64,
    seldepth_count: usize,
    nps: f64,
    pv_san: String,
    status_msg: String,
    flipped: bool,
    auto_engine_play: bool,
    book_file: String,

    // Async Worker Threading
    tx_search: Sender<SearchRequest>,
    rx_response: Receiver<SearchResponse>,
    search_id_counter: u64,
    active_search_id: Option<u64>,
    is_searching: bool,

    // Lichess Piece Textures Cache
    piece_textures: std::collections::HashMap<(PieceType, Color), egui::TextureHandle>,
}

impl Default for ChessGuiApp {
    fn default() -> Self {
        magic::get_magic_tables();
        zobrist::get_zobrist_keys();
        nnue::get_nnue_lock();

        let board = Board::startpos();
        let legal_moves = board.generate_legal_moves();

        let (tx_req, rx_req) = channel::<SearchRequest>();
        let (tx_res, rx_res) = channel::<SearchResponse>();

        // Spawn persistent background search worker thread
        thread::spawn(move || {
            while let Ok(req) = rx_req.recv() {
                // Check opening book first
                if let Some(bm) = book::probe_book(&req.board, &req.book_file) {
                    let san_str = san::to_san(&req.board, &bm);
                    let res = SearchResponse {
                        id: req.id,
                        best_move: Some(bm),
                        score: 0,
                        nodes: 1,
                        seldepth: 1,
                        nps: 0.0,
                        pv_san: san_str,
                        is_book: true,
                    };
                    let _ = tx_res.send(res);
                    continue;
                }

                let start = Instant::now();
                let search_res = search::search_with_history(&req.board, req.depth, &req.game_history);
                let elapsed = start.elapsed();

                let nps = if elapsed.as_secs_f64() > 0.0 {
                    (search_res.nodes as f64) / elapsed.as_secs_f64()
                } else {
                    0.0
                };

                let pv_san = san::format_pv_san(&req.board, &search_res.pv);

                let res = SearchResponse {
                    id: req.id,
                    best_move: search_res.best_move,
                    score: search_res.score,
                    nodes: search_res.nodes,
                    seldepth: search_res.seldepth,
                    nps,
                    pv_san,
                    is_book: false,
                };

                let _ = tx_res.send(res);
            }
        });

        Self {
            board,
            selected_sq: None,
            dragged_sq: None,
            premove: None,
            legal_moves,
            moves_for_selected: Vec::new(),
            last_move: None,
            history: Vec::new(),
            game_mode: GameMode::HumanVsEngine,
            board_theme: BoardTheme::EmeraldWood,
            player_color: Color::White,
            depth: 6,
            eval_score: 0,
            nodes_count: 0,
            seldepth_count: 0,
            nps: 0.0,
            pv_san: String::new(),
            status_msg: "White to move".to_string(),
            flipped: false,
            auto_engine_play: false,
            book_file: "book.bin".to_string(),
            tx_search: tx_req,
            rx_response: rx_res,
            search_id_counter: 0,
            active_search_id: None,
            is_searching: false,
            piece_textures: std::collections::HashMap::new(),
        }
    }
}

impl ChessGuiApp {
    fn reset_game(&mut self) {
        self.board = Board::startpos();
        self.selected_sq = None;
        self.dragged_sq = None;
        self.premove = None;
        self.legal_moves = self.board.generate_legal_moves();
        self.moves_for_selected.clear();
        self.last_move = None;
        self.history.clear();
        self.eval_score = 0;
        self.nodes_count = 0;
        self.seldepth_count = 0;
        self.nps = 0.0;
        self.pv_san.clear();
        self.status_msg = "Game reset. White to move".to_string();
        self.auto_engine_play = false;
        self.active_search_id = None;
        self.is_searching = false;
    }

    fn collect_game_hashes(&self) -> Vec<u64> {
        let mut hashes = Vec::new();
        let mut b = Board::startpos();
        hashes.push(zobrist::get_polyglot_hash(&b));
        for item in &self.history {
            b = b.make_move(&item.raw_move);
            hashes.push(zobrist::get_polyglot_hash(&b));
        }
        hashes
    }

    fn make_move(&mut self, m: Move) {
        let san_str = san::to_san(&self.board, &m);
        let move_num = (self.history.len() as u16 / 2) + 1;
        let side = self.board.side_to_move;

        self.board = self.board.make_move(&m);
        self.last_move = Some(m);

        let item = MoveHistoryItem {
            move_number: move_num,
            color: side,
            raw_move: m,
            san_move: san_str,
            eval_score: self.eval_score,
        };
        self.history.push(item);

        self.selected_sq = None;
        self.dragged_sq = None;
        self.moves_for_selected.clear();
        self.legal_moves = self.board.generate_legal_moves();

        if self.legal_moves.is_empty() {
            if self.board.is_in_check(self.board.side_to_move) {
                let winner = self.board.side_to_move.opposite();
                self.status_msg = format!("🏆 CHECKMATE! {:?} wins!", winner);
            } else {
                self.status_msg = "🤝 STALEMATE! Game drawn.".to_string();
            }
        } else {
            let side_str = if self.board.side_to_move == Color::White { "White" } else { "Black" };
            if self.board.is_in_check(self.board.side_to_move) {
                self.status_msg = format!("⚠️ {} to move (CHECK!)", side_str);
            } else {
                self.status_msg = format!("{} to move", side_str);
            }
        }

        // Automatically trigger premove if queued and legal
        self.check_and_execute_premove();
    }

    fn check_and_execute_premove(&mut self) {
        if let Some((p_from, p_to)) = self.premove {
            let premove_match = self.legal_moves.iter().find(|m| m.from == p_from && m.to == p_to).cloned();
            self.premove = None;

            if let Some(pm) = premove_match {
                let from_name = format!("{}{}", (b'a' + (p_from % 8)) as char, p_from / 8 + 1);
                let to_name = format!("{}{}", (b'a' + (p_to % 8)) as char, p_to / 8 + 1);
                self.status_msg = format!("⚡ Premove executed: {} ➔ {}", from_name, to_name);
                self.make_move(pm);
            }
        }
    }

    fn dispatch_async_search(&mut self) {
        if self.is_searching || self.legal_moves.is_empty() {
            return;
        }

        self.search_id_counter += 1;
        let req_id = self.search_id_counter;

        let req = SearchRequest {
            id: req_id,
            board: self.board.clone(),
            depth: self.depth,
            book_file: self.book_file.clone(),
            game_history: self.collect_game_hashes(),
        };

        if self.tx_search.send(req).is_ok() {
            self.is_searching = true;
            self.active_search_id = Some(req_id);
            self.status_msg = format!("⚡ Engine analyzing at depth {}...", self.depth);
        }
    }

    fn poll_search_results(&mut self, ctx: &egui::Context) {
        if let Ok(res) = self.rx_response.try_recv() {
            if self.active_search_id == Some(res.id) {
                self.is_searching = false;
                self.active_search_id = None;

                self.eval_score = res.score;
                self.nodes_count = res.nodes;
                self.seldepth_count = res.seldepth;
                self.nps = res.nps;
                self.pv_san = res.pv_san.clone();

                if let Some(bm) = res.best_move {
                    if res.is_book {
                        let san_move = san::to_san(&self.board, &bm);
                        self.status_msg = format!("📖 Opening Book: {}", san_move);
                    }
                    self.make_move(bm);
                }
                ctx.request_repaint();
            }
        }
    }

    fn build_pgn_string(&self) -> String {
        let mut pgn = String::new();
        pgn.push_str("[Event \"My Chess Engine Match\"]\n");
        pgn.push_str("[Site \"Local Desktop GUI\"]\n");
        pgn.push_str("[Result \"*\"]\n\n");

        let mut current_pair = String::new();
        for item in &self.history {
            if item.color == Color::White {
                current_pair = format!("{}. {}", item.move_number, item.san_move);
            } else {
                pgn.push_str(&format!("{} {} ", current_pair, item.san_move));
                current_pair.clear();
            }
        }
        if !current_pair.is_empty() {
            pgn.push_str(&current_pair);
        }
        pgn
    }

    fn get_piece_texture(
        &mut self,
        ctx: &egui::Context,
        pt: PieceType,
        color: Color,
    ) -> &egui::TextureHandle {
        self.piece_textures.entry((pt, color)).or_insert_with(|| {
            let (name, bytes): (&str, &[u8]) = match (pt, color) {
                (PieceType::Pawn, Color::White) => ("wP", include_bytes!("../assets/pieces/wP.png")),
                (PieceType::Knight, Color::White) => ("wN", include_bytes!("../assets/pieces/wN.png")),
                (PieceType::Bishop, Color::White) => ("wB", include_bytes!("../assets/pieces/wB.png")),
                (PieceType::Rook, Color::White) => ("wR", include_bytes!("../assets/pieces/wR.png")),
                (PieceType::Queen, Color::White) => ("wQ", include_bytes!("../assets/pieces/wQ.png")),
                (PieceType::King, Color::White) => ("wK", include_bytes!("../assets/pieces/wK.png")),
                (PieceType::Pawn, Color::Black) => ("bP", include_bytes!("../assets/pieces/bP.png")),
                (PieceType::Knight, Color::Black) => ("bN", include_bytes!("../assets/pieces/bN.png")),
                (PieceType::Bishop, Color::Black) => ("bB", include_bytes!("../assets/pieces/bB.png")),
                (PieceType::Rook, Color::Black) => ("bR", include_bytes!("../assets/pieces/bR.png")),
                (PieceType::Queen, Color::Black) => ("bQ", include_bytes!("../assets/pieces/bQ.png")),
                (PieceType::King, Color::Black) => ("bK", include_bytes!("../assets/pieces/bK.png")),
            };
            let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
                .expect("Failed to decode PNG piece texture")
                .to_rgba8();
            let (w, h) = (img.width() as usize, img.height() as usize);
            let color_img = egui::ColorImage::from_rgba_unmultiplied([w, h], img.as_raw());
            ctx.load_texture(name, color_img, egui::TextureOptions::LINEAR)
        })
    }

    fn piece_symbol(pt: PieceType, color: Color) -> &'static str {
        match (pt, color) {
            (PieceType::King, Color::White) => "♔",
            (PieceType::Queen, Color::White) => "♕",
            (PieceType::Rook, Color::White) => "♖",
            (PieceType::Bishop, Color::White) => "♗",
            (PieceType::Knight, Color::White) => "♘",
            (PieceType::Pawn, Color::White) => "♙",
            (PieceType::King, Color::Black) => "♚",
            (PieceType::Queen, Color::Black) => "♛",
            (PieceType::Rook, Color::Black) => "♜",
            (PieceType::Bishop, Color::Black) => "♝",
            (PieceType::Knight, Color::Black) => "♞",
            (PieceType::Pawn, Color::Black) => "♟",
        }
    }

    fn coords_to_sq(&self, pos: Pos2, rect: Rect, square_size: f32) -> Option<u8> {
        if !rect.contains(pos) {
            return None;
        }

        let rel_x = pos.x - rect.min.x;
        let rel_y = pos.y - rect.min.y;

        let file = (rel_x / square_size).floor() as i32;
        let rank_idx = (rel_y / square_size).floor() as i32;

        if file < 0 || file >= 8 || rank_idx < 0 || rank_idx >= 8 {
            return None;
        }

        let (rank, f) = if self.flipped {
            (rank_idx, 7 - file)
        } else {
            (7 - rank_idx, file)
        };

        Some((rank * 8 + f) as u8)
    }
}

impl eframe::App for ChessGuiApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Apply Dark Obsidian Theme
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = Color32::from_rgb(15, 23, 42); // #0F172A Slate 900
        visuals.window_fill = Color32::from_rgb(30, 41, 59); // #1E293B Slate 800
        visuals.widgets.noninteractive.bg_fill = Color32::from_rgb(30, 41, 59);
        visuals.widgets.inactive.bg_fill = Color32::from_rgb(51, 65, 85);
        visuals.widgets.hovered.bg_fill = Color32::from_rgb(71, 85, 105);
        visuals.widgets.active.bg_fill = Color32::from_rgb(6, 182, 212); // Cyan 500
        ctx.set_visuals(visuals);

        self.poll_search_results(ctx);

        if self.is_searching || (self.game_mode == GameMode::EngineVsEngine && self.auto_engine_play) {
            ctx.request_repaint();
        }

        // Auto Trigger Engine Search
        if !self.is_searching && !self.legal_moves.is_empty() {
            if self.auto_engine_play && self.game_mode == GameMode::EngineVsEngine {
                self.dispatch_async_search();
                ctx.request_repaint();
            } else if self.game_mode == GameMode::HumanVsEngine
                && self.board.side_to_move != self.player_color
            {
                self.dispatch_async_search();
            }
        }

        // Top Modern Header Bar
        egui::TopBottomPanel::top("top_panel")
            .frame(egui::Frame::none().fill(Color32::from_rgb(15, 23, 42)).inner_margin(12.0))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.heading(
                        egui::RichText::new("♟ MY CHESS ENGINE")
                            .strong()
                            .size(20.0)
                            .color(Color32::from_rgb(248, 250, 252)),
                    );

                    ui.label(
                        egui::RichText::new("NNUE & Graph Search Edition")
                            .small()
                            .color(Color32::from_rgb(6, 182, 212)),
                    );

                    if let Some((p_from, p_to)) = self.premove {
                        let from_name = format!("{}{}", (b'a' + (p_from % 8)) as char, p_from / 8 + 1);
                        let to_name = format!("{}{}", (b'a' + (p_to % 8)) as char, p_to / 8 + 1);
                        ui.label(
                            egui::RichText::new(format!("🔮 Premove: {}➔{}", from_name, to_name))
                                .strong()
                                .color(Color32::from_rgb(192, 132, 252)),
                        );
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if self.is_searching {
                            ui.spinner();
                            ui.label(
                                egui::RichText::new(&self.status_msg)
                                    .color(Color32::from_rgb(245, 158, 11))
                                    .strong(),
                            );
                        } else {
                            ui.label(
                                egui::RichText::new(&self.status_msg)
                                    .color(Color32::from_rgb(16, 185, 129))
                                    .strong(),
                            );
                        }
                    });
                });
            });

        // Left Control Panel & Real-time Analytics Dashboard
        egui::SidePanel::left("left_panel")
            .default_width(320.0)
            .frame(egui::Frame::none().fill(Color32::from_rgb(30, 41, 59)).inner_margin(14.0))
            .show(ctx, |ui| {
                ui.heading(egui::RichText::new("⚙️ Engine Controls").size(16.0).strong().color(Color32::WHITE));
                ui.add_space(8.0);

                ui.horizontal(|ui| {
                    if ui.button("✨ New Game").clicked() {
                        self.reset_game();
                    }
                    if ui.button("🔄 Flip Board").clicked() {
                        self.flipped = !self.flipped;
                    }
                    if self.premove.is_some() {
                        if ui.button("🔮 Clear Premove").clicked() {
                            self.premove = None;
                            self.status_msg = "Premove cleared".to_string();
                        }
                    }
                });

                ui.add_space(10.0);
                ui.label(egui::RichText::new("Game Mode:").strong().color(Color32::from_rgb(148, 163, 184)));
                ui.radio_value(&mut self.game_mode, GameMode::HumanVsEngine, "🤖 Human vs Engine");
                ui.radio_value(&mut self.game_mode, GameMode::HumanVsHuman, "👥 Human vs Human");
                ui.radio_value(&mut self.game_mode, GameMode::EngineVsEngine, "⚡ Engine vs Engine");
                ui.radio_value(&mut self.game_mode, GameMode::Analysis, "🔍 Free Analysis");

                if self.game_mode == GameMode::HumanVsEngine {
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new("Play As:").strong().color(Color32::from_rgb(148, 163, 184)));
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut self.player_color, Color::White, "⚪ White");
                        ui.radio_value(&mut self.player_color, Color::Black, "⚫ Black");
                    });
                }

                if self.game_mode == GameMode::EngineVsEngine {
                    ui.add_space(6.0);
                    let btn_txt = if self.auto_engine_play { "⏸ Pause Self-Play" } else { "▶ Start Self-Play" };
                    if ui.button(btn_txt).clicked() {
                        self.auto_engine_play = !self.auto_engine_play;
                        if self.auto_engine_play {
                            self.dispatch_async_search();
                        }
                    }
                }

                ui.add_space(10.0);
                ui.label(egui::RichText::new("Board Theme:").strong().color(Color32::from_rgb(148, 163, 184)));
                ui.horizontal(|ui| {
                    ui.radio_value(&mut self.board_theme, BoardTheme::EmeraldWood, "Emerald");
                    ui.radio_value(&mut self.board_theme, BoardTheme::MidnightCyber, "Cyber");
                    ui.radio_value(&mut self.board_theme, BoardTheme::ClassicWalnut, "Walnut");
                });

                ui.add_space(10.0);
                ui.label(egui::RichText::new(format!("Search Depth: {}", self.depth)).strong().color(Color32::from_rgb(148, 163, 184)));
                ui.add(egui::Slider::new(&mut self.depth, 1..=12));

                ui.add_space(8.0);
                if self.is_searching {
                    ui.button("⚡ Engine Thinking...").on_hover_text("Search running asynchronously");
                } else if ui.button("⚡ Trigger Engine Move").clicked() {
                    self.dispatch_async_search();
                }

                ui.add_space(14.0);
                ui.separator();
                ui.heading(egui::RichText::new("📊 Live Analytics").size(16.0).strong().color(Color32::WHITE));
                ui.add_space(6.0);

                let eval_cp = self.eval_score;
                let eval_str = if eval_cp.abs() > 25000 {
                    let mate_in = (30000 - eval_cp.abs() + 1) / 2;
                    format!("M{}", if eval_cp > 0 { mate_in } else { -mate_in })
                } else {
                    format!("{:.2}", (eval_cp as f32) / 100.0)
                };

                egui::Grid::new("analytics_grid")
                    .num_columns(2)
                    .spacing([16.0, 6.0])
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new("Eval Advantage:").color(Color32::from_rgb(148, 163, 184)));
                        ui.label(egui::RichText::new(format!("{} cp ({})", eval_cp, eval_str)).strong().color(Color32::from_rgb(16, 185, 129)));
                        ui.end_row();

                        ui.label(egui::RichText::new("Selective Depth:").color(Color32::from_rgb(148, 163, 184)));
                        ui.label(egui::RichText::new(format!("{} ply", self.seldepth_count)).strong().color(Color32::from_rgb(192, 132, 252)));
                        ui.end_row();

                        ui.label(egui::RichText::new("Nodes Searched:").color(Color32::from_rgb(148, 163, 184)));
                        ui.label(egui::RichText::new(format!("{}", self.nodes_count)).strong().color(Color32::WHITE));
                        ui.end_row();

                        ui.label(egui::RichText::new("Search Speed:").color(Color32::from_rgb(148, 163, 184)));
                        let nps_fmt = if self.nps >= 1_000_000.0 {
                            format!("{:.2} MN/s", self.nps / 1_000_000.0)
                        } else {
                            format!("{:.1} kN/s", self.nps / 1_000.0)
                        };
                        ui.label(egui::RichText::new(nps_fmt).strong().color(Color32::from_rgb(6, 182, 212)));
                        ui.end_row();
                    });

                if !self.pv_san.is_empty() {
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new("Best PV Line (SAN):").strong().color(Color32::from_rgb(148, 163, 184)));
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(&self.pv_san)
                                .monospace()
                                .size(11.0)
                                .color(Color32::from_rgb(203, 213, 225)),
                        )
                        .wrap(true),
                    );
                }

                ui.add_space(14.0);
                ui.separator();

                ui.horizontal(|ui| {
                    ui.heading(egui::RichText::new("📋 Move History (SAN)").size(16.0).strong().color(Color32::WHITE));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("📋 Copy PGN").clicked() {
                            ui.output_mut(|o| o.copied_text = self.build_pgn_string());
                        }
                    });
                });
                ui.add_space(6.0);

                // Tablewise Move History Display
                egui::ScrollArea::vertical().max_height(220.0).stick_to_bottom(true).show(ui, |ui| {
                    egui::Grid::new("tablewise_history_grid")
                        .striped(true)
                        .min_col_width(45.0)
                        .spacing([10.0, 4.0])
                        .show(ui, |ui| {
                            ui.label(egui::RichText::new("#").strong().color(Color32::from_rgb(148, 163, 184)));
                            ui.label(egui::RichText::new("White").strong().color(Color32::from_rgb(248, 250, 252)));
                            ui.label(egui::RichText::new("Eval").strong().color(Color32::from_rgb(6, 182, 212)));
                            ui.label(egui::RichText::new("Black").strong().color(Color32::from_rgb(248, 250, 252)));
                            ui.label(egui::RichText::new("Eval").strong().color(Color32::from_rgb(6, 182, 212)));
                            ui.end_row();

                            let mut i = 0;
                            while i < self.history.len() {
                                let white_item = &self.history[i];
                                let move_num_str = format!("{}.", white_item.move_number);

                                ui.label(egui::RichText::new(move_num_str).color(Color32::from_rgb(148, 163, 184)));
                                ui.label(egui::RichText::new(&white_item.san_move).strong().color(Color32::WHITE));

                                let w_eval_str = format!("{:.1}", (white_item.eval_score as f32) / 100.0);
                                ui.label(egui::RichText::new(w_eval_str).small().color(Color32::from_rgb(148, 163, 184)));

                                if i + 1 < self.history.len() {
                                    let black_item = &self.history[i + 1];
                                    ui.label(egui::RichText::new(&black_item.san_move).strong().color(Color32::from_rgb(203, 213, 225)));

                                    let b_eval_str = format!("{:.1}", (black_item.eval_score as f32) / 100.0);
                                    ui.label(egui::RichText::new(b_eval_str).small().color(Color32::from_rgb(148, 163, 184)));
                                    i += 2;
                                } else {
                                    ui.label("");
                                    ui.label("");
                                    i += 1;
                                }
                                ui.end_row();
                            }
                        });
                });
            });

        // Central Area: Vertical Evaluation Bar + Chessboard
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(Color32::from_rgb(15, 23, 42)).inner_margin(16.0))
            .show(ctx, |ui| {
                let avail = ui.available_size();
                let board_size = avail.x.min(avail.y) * 0.92;
                let square_size = board_size / 8.0;

                ui.horizontal(|ui| {
                    // 1. Live Interactive Vertical Evaluation Bar
                    let eval_bar_width = 22.0;
                    let (bar_rect, _) = ui.allocate_exact_size(Vec2::new(eval_bar_width, board_size), Sense::hover());
                    let bar_painter = ui.painter_at(bar_rect);

                    let eval_cp = self.eval_score;
                    let win_prob = (1.0 / (1.0 + 10.0f32.powf(- (eval_cp as f32) / 400.0))).clamp(0.05, 0.95);
                    let white_height = board_size * win_prob;
                    let black_height = board_size - white_height;

                    // Black top rect
                    let black_rect = Rect::from_min_size(bar_rect.min, Vec2::new(eval_bar_width, black_height));
                    bar_painter.rect_filled(black_rect, 4.0, Color32::from_rgb(30, 41, 59));

                    // White bottom rect
                    let white_rect = Rect::from_min_size(
                        Pos2::new(bar_rect.min.x, bar_rect.min.y + black_height),
                        Vec2::new(eval_bar_width, white_height),
                    );
                    bar_painter.rect_filled(white_rect, 4.0, Color32::from_rgb(248, 250, 252));
                    bar_painter.rect_stroke(bar_rect, 4.0, Stroke::new(1.0_f32, Color32::from_rgb(71, 85, 105)));

                    // Eval text inside bar
                    let score_display = if eval_cp >= 0 {
                        format!("+{:.1}", (eval_cp as f32) / 100.0)
                    } else {
                        format!("{:.1}", (eval_cp as f32) / 100.0)
                    };
                    bar_painter.text(
                        bar_rect.center(),
                        Align2::CENTER_CENTER,
                        score_display,
                        FontId::proportional(10.0),
                        Color32::from_rgb(6, 182, 212),
                    );

                    ui.add_space(10.0);

                    // 2. Main Interactive Chessboard
                    let (rect, response) = ui.allocate_exact_size(Vec2::splat(board_size), Sense::click_and_drag());
                    let painter = ui.painter_at(rect);

                    // Secondary Click or ESC to cancel premove
                    if response.secondary_clicked() || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                        if self.premove.is_some() {
                            self.premove = None;
                            self.status_msg = "Premove canceled".to_string();
                        }
                    }

                    let pointer_pos = ctx.pointer_latest_pos();
                    let is_pointer_down = ctx.input(|i| i.pointer.primary_down());
                    let is_pointer_released = ctx.input(|i| i.pointer.primary_released());

                    let can_human_move = match self.game_mode {
                        GameMode::HumanVsEngine => self.board.side_to_move == self.player_color && !self.is_searching,
                        GameMode::HumanVsHuman | GameMode::Analysis => !self.is_searching,
                        GameMode::EngineVsEngine => false,
                    };

                    // Handle Drag Start
                    if response.drag_started() {
                        if let Some(pos) = pointer_pos {
                            if let Some(sq) = self.coords_to_sq(pos, rect, square_size) {
                                if can_human_move {
                                    if let Some((_, c)) = self.board.piece_at(sq) {
                                        if c == self.board.side_to_move {
                                            self.dragged_sq = Some(sq);
                                            self.selected_sq = Some(sq);
                                            self.moves_for_selected = self.legal_moves.iter().filter(|m| m.from == sq).cloned().collect();
                                        }
                                    }
                                } else {
                                    // Premove drag start
                                    if let Some((_, c)) = self.board.piece_at(sq) {
                                        let my_color = if self.game_mode == GameMode::HumanVsEngine {
                                            self.player_color
                                        } else {
                                            self.board.side_to_move
                                        };
                                        if c == my_color {
                                            self.dragged_sq = Some(sq);
                                            self.selected_sq = Some(sq);
                                            self.moves_for_selected.clear();
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // Handle Drag Drop / Release
                    if is_pointer_released {
                        if let Some(from_sq) = self.dragged_sq {
                            if let Some(pos) = pointer_pos {
                                if let Some(to_sq) = self.coords_to_sq(pos, rect, square_size) {
                                    if can_human_move {
                                        if let Some(&m) = self.moves_for_selected.iter().find(|m| m.to == to_sq) {
                                            self.make_move(m);
                                        }
                                    } else if from_sq != to_sq {
                                        // Set Premove
                                        self.premove = Some((from_sq, to_sq));
                                        let from_name = format!("{}{}", (b'a' + (from_sq % 8)) as char, from_sq / 8 + 1);
                                        let to_name = format!("{}{}", (b'a' + (to_sq % 8)) as char, to_sq / 8 + 1);
                                        self.status_msg = format!("🔮 Premove Queued: {} ➔ {} (Right-click to cancel)", from_name, to_name);
                                        self.selected_sq = None;
                                    }
                                }
                            }
                            self.dragged_sq = None;
                        }
                    }

                    let (light_col, dark_col) = self.board_theme.colors();

                    // Render Squares and Pieces
                    for r in 0..8 {
                        for f in 0..8 {
                            let (rank, file) = if self.flipped {
                                (r, 7 - f)
                            } else {
                                (7 - r, f)
                            };

                            let sq = (rank * 8 + file) as u8;
                            let is_light = (rank + file) % 2 != 0;

                            let sq_rect = Rect::from_min_size(
                                Pos2::new(rect.min.x + (f as f32) * square_size, rect.min.y + (r as f32) * square_size),
                                Vec2::splat(square_size),
                            );

                            let base_color = if is_light { light_col } else { dark_col };
                            painter.rect_filled(sq_rect, 0.0, base_color);

                            // Highlight Selected / Dragged Origin Square
                            if self.selected_sq == Some(sq) || self.dragged_sq == Some(sq) {
                                painter.rect_filled(sq_rect, 0.0, Color32::from_rgba_unmultiplied(250, 204, 21, 150));
                            }

                            // Highlight Last Move Gradient Path
                            if let Some(m) = self.last_move {
                                if m.from == sq || m.to == sq {
                                    painter.rect_filled(sq_rect, 0.0, Color32::from_rgba_unmultiplied(6, 182, 212, 120));
                                }
                            }

                            // Highlight Premove Target Squares
                            if let Some((p_from, p_to)) = self.premove {
                                if sq == p_from || sq == p_to {
                                    painter.rect_filled(sq_rect, 0.0, Color32::from_rgba_unmultiplied(168, 85, 247, 160));
                                    painter.rect_stroke(sq_rect, 0.0, Stroke::new(2.0_f32, Color32::from_rgb(192, 132, 252)));
                                }
                            }

                            // Highlight Check Warning on King
                            if self.board.is_in_check(self.board.side_to_move) {
                                if let Some((PieceType::King, c)) = self.board.piece_at(sq) {
                                    if c == self.board.side_to_move {
                                        painter.rect_filled(sq_rect, 0.0, Color32::from_rgba_unmultiplied(239, 68, 68, 180));
                                    }
                                }
                            }

                            // Highlight Legal Destination Targets
                            if self.moves_for_selected.iter().any(|m| m.to == sq) {
                                let center = sq_rect.center();
                                if self.board.piece_at(sq).is_some() {
                                    painter.circle_stroke(center, square_size * 0.4, Stroke::new(3.0_f32, Color32::from_rgb(16, 185, 129)));
                                } else {
                                    painter.circle_filled(center, square_size * 0.18, Color32::from_rgba_unmultiplied(16, 185, 129, 200));
                                }
                            }

                            // Render Static Piece Icon (Lichess cburnett set)
                            if self.dragged_sq != Some(sq) {
                                if let Some((pt, color)) = self.board.piece_at(sq) {
                                    let texture = self.get_piece_texture(ctx, pt, color);
                                    let piece_rect = sq_rect.shrink(square_size * 0.04);
                                    painter.image(
                                        texture.id(),
                                        piece_rect,
                                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                        Color32::WHITE,
                                    );
                                }
                            }

                            // Render Square Coordinate Labels (a-h on rank 0, 1-8 on file 0)
                            if r == 7 {
                                let file_label = ((if self.flipped { 7 - f } else { f } as u8 + b'a') as char).to_string();
                                painter.text(
                                    Pos2::new(sq_rect.max.x - 6.0, sq_rect.max.y - 6.0),
                                    Align2::RIGHT_BOTTOM,
                                    file_label,
                                    FontId::proportional(square_size * 0.18),
                                    if is_light { dark_col } else { light_col },
                                );
                            }
                            if f == 0 {
                                let rank_label = ((if self.flipped { r } else { 7 - r } as u8 + b'1') as char).to_string();
                                painter.text(
                                    Pos2::new(sq_rect.min.x + 6.0, sq_rect.min.y + 6.0),
                                    Align2::LEFT_TOP,
                                    rank_label,
                                    FontId::proportional(square_size * 0.18),
                                    if is_light { dark_col } else { light_col },
                                );
                            }

                            // Mouse Click Handling (Click-to-move / Premove)
                            let sq_response = ui.interact(sq_rect, ui.id().with(sq), Sense::click());
                            if sq_response.clicked() {
                                if can_human_move {
                                    if let Some(_selected) = self.selected_sq {
                                        if let Some(&m) = self.moves_for_selected.iter().find(|m| m.to == sq) {
                                            self.make_move(m);
                                        } else if let Some((_, c)) = self.board.piece_at(sq) {
                                            if c == self.board.side_to_move {
                                                self.selected_sq = Some(sq);
                                                self.moves_for_selected = self.legal_moves.iter().filter(|m| m.from == sq).cloned().collect();
                                            } else {
                                                self.selected_sq = None;
                                                self.moves_for_selected.clear();
                                            }
                                        } else {
                                            self.selected_sq = None;
                                            self.moves_for_selected.clear();
                                        }
                                    } else if let Some((_, c)) = self.board.piece_at(sq) {
                                        if c == self.board.side_to_move {
                                            self.selected_sq = Some(sq);
                                            self.moves_for_selected = self.legal_moves.iter().filter(|m| m.from == sq).cloned().collect();
                                        }
                                    }
                                } else {
                                    // Handle Premove click
                                    if let Some(selected) = self.selected_sq {
                                        if selected != sq {
                                            self.premove = Some((selected, sq));
                                            let from_name = format!("{}{}", (b'a' + (selected % 8)) as char, selected / 8 + 1);
                                            let to_name = format!("{}{}", (b'a' + (sq % 8)) as char, sq / 8 + 1);
                                            self.status_msg = format!("🔮 Premove Queued: {} ➔ {} (Right-click to cancel)", from_name, to_name);
                                            self.selected_sq = None;
                                        } else {
                                            self.selected_sq = None;
                                        }
                                    } else if let Some((_, c)) = self.board.piece_at(sq) {
                                        let my_color = if self.game_mode == GameMode::HumanVsEngine {
                                            self.player_color
                                        } else {
                                            self.board.side_to_move
                                        };
                                        if c == my_color {
                                            self.selected_sq = Some(sq);
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // Render Vector Directional Arrow for Active Premove
                    if let Some((p_from, p_to)) = self.premove {
                        let get_sq_center = |sq: u8| -> Pos2 {
                            let rank = sq / 8;
                            let file = sq % 8;
                            let (r, f) = if self.flipped { (rank, 7 - file) } else { (7 - rank, file) };
                            Pos2::new(rect.min.x + (f as f32 + 0.5) * square_size, rect.min.y + (r as f32 + 0.5) * square_size)
                        };

                        let p1 = get_sq_center(p_from);
                        let p2 = get_sq_center(p_to);

                        let arrow_stroke = Stroke::new(4.0_f32, Color32::from_rgba_unmultiplied(192, 132, 252, 230));
                        painter.line_segment([p1, p2], arrow_stroke);

                        let dir = (p2 - p1).normalized();
                        let perp = Vec2::new(-dir.y, dir.x);
                        let arrow_p1 = p2 - dir * 16.0 + perp * 8.0;
                        let arrow_p2 = p2 - dir * 16.0 - perp * 8.0;
                        painter.line_segment([p2, arrow_p1], arrow_stroke);
                        painter.line_segment([p2, arrow_p2], arrow_stroke);
                    }

                    // Floating Dragged Piece under Mouse Cursor (Lichess Icon)
                    if let Some(drag_sq) = self.dragged_sq {
                        if is_pointer_down {
                            if let Some(pos) = pointer_pos {
                                if let Some((pt, color)) = self.board.piece_at(drag_sq) {
                                    let texture = self.get_piece_texture(ctx, pt, color);
                                    let drag_size = Vec2::splat(square_size * 0.9);
                                    let drag_rect = Rect::from_center_size(pos, drag_size);

                                    painter.circle_filled(pos, square_size * 0.42, Color32::from_rgba_unmultiplied(6, 182, 212, 100));

                                    painter.image(
                                        texture.id(),
                                        drag_rect,
                                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                        Color32::WHITE,
                                    );

                                    ctx.request_repaint();
                                }
                            }
                        }
                    }
                });
            });
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("My Chess Engine - Bleeding-Edge Edition")
            .with_inner_size([1120.0, 780.0]),
        ..Default::default()
    };

    eframe::run_native(
        "My Chess Engine",
        options,
        Box::new(|_cc| Box::new(ChessGuiApp::default())),
    )
}

