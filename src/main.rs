// src/main.rs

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

use std::env;
use std::fs;
use std::time::Instant;

fn main() {
    let args: Vec<String> = env::args().collect();

    // Pre-initialize magic tables, zobrist keys, and NNUE weights
    magic::get_magic_tables();
    zobrist::get_zobrist_keys();
    nnue::get_nnue_lock();

    if args.len() > 1 && args[1] == "--test" {
        run_engine_test_suite();
    } else {
        // Default execution mode: Standard UCI loop for Lichess / GUIs
        uci::run_uci_loop();
    }
}

fn run_engine_test_suite() {
    println!("=== My Chess Engine - Stockfish NNUE & EPD Test Suite ===");

    // 1. EPD Opening Book Test
    let sample_epd = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - bm e4; c0 \"King's Pawn\";\n\
                      rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - bm Nf3;\n";
    let epd_file_path = "test_book.epd";
    let _ = fs::write(epd_file_path, sample_epd);

    println!("\n--- Testing EPD Book Parsing ---");
    if let Ok(epd_book) = epd::EpdBook::load_from_file(epd_file_path) {
        let start_board = board::Board::startpos();
        if let Some(bm) = epd_book.probe(&start_board) {
            println!("EPD Opening Book Probed Move for Startpos: {} [SUCCESS]", bm.uci());
        } else {
            println!("EPD Probing Failed!");
        }
    }

    // 2. Stockfish NNUE Evaluation & Search Test Positions
    let test_positions = [
        ("Start Position (Depth 10)", "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1", 10),
        ("Kiwipete / Tricky Position (Depth 8)", "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1", 8),
        ("Mate in 2 Position (Depth 6)", "r1bqkb1r/pppp1ppp/2n2n2/4p2Q/2B1P3/8/PPPP1PPP/RNB1K1NR w KQkq - 0 1", 6),
        ("Endgame Position (Depth 10)", "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1", 10),
    ];

    for (name, fen, depth) in test_positions {
        println!("\n--- Position: {} ---", name);
        println!("FEN: {}", fen);

        let board = board::Board::from_fen(fen).expect("Failed to parse FEN");
        
        let start = Instant::now();
        let result = search::search(&board, depth);
        let duration = start.elapsed();

        if let Some(bm) = result.best_move {
            println!("Best Move: {} | Score: {} cp | Nodes: {} | Time: {:?}", bm.uci(), result.score, result.nodes, duration);
            if duration.as_secs_f64() > 0.0 {
                let nps = (result.nodes as f64) / duration.as_secs_f64();
                println!("Stockfish NNUE Search Speed: {:.0} nodes/sec", nps);
            }
        }
    }

    let _ = fs::remove_file(epd_file_path);
}
