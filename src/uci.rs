// src/uci.rs

use std::io::{self, BufRead};
use crate::board::Board;
use crate::book;
use crate::nnue;
use crate::search;

pub struct UciState {
    pub board: Board,
    pub book_file: String,
    pub eval_file: String,
}

impl UciState {
    pub fn new() -> Self {
        Self {
            board: Board::startpos(),
            book_file: "book.bin".to_string(),
            eval_file: "nn-0000000000a0.nnue".to_string(),
        }
    }
}

pub fn run_uci_loop() {
    let mut state = UciState::new();
    let stdin = io::stdin();

    for line in stdin.lock().lines() {
        let line = match line {
            Ok(l) => l.trim().to_string(),
            Err(_) => break,
        };

        if line.is_empty() {
            continue;
        }

        let tokens: Vec<&str> = line.split_whitespace().collect();
        let cmd = tokens[0];

        match cmd {
            "uci" => {
                println!("id name my_chess_engine v0.1.0");
                println!("id author AGY Chess Team");
                println!("option name BookFile type string default book.bin");
                println!("option name EvalFile type string default nn-0000000000a0.nnue");
                println!("uciok");
            }
            "isready" => {
                println!("readyok");
            }
            "ucinewgame" => {
                state.board = Board::startpos();
            }
            "setoption" => {
                // e.g. setoption name BookFile value my_book.bin
                if tokens.len() >= 5 && tokens[1] == "name" {
                    let opt_name = tokens[2];
                    let val = tokens[4];

                    if opt_name.eq_ignore_ascii_case("BookFile") {
                        state.book_file = val.to_string();
                        println!("info string Book file set to {}", state.book_file);
                    } else if opt_name.eq_ignore_ascii_case("EvalFile") {
                        state.eval_file = val.to_string();
                        if let Ok(loaded) = nnue::NnueWeights::load_from_file(&state.eval_file) {
                            let lock = nnue::get_nnue_lock();
                            *lock.write().unwrap() = loaded;
                            println!("info string Successfully loaded NNUE eval file {}", state.eval_file);
                        } else {
                            println!("info string Failed to load NNUE file {}", state.eval_file);
                        }
                    }
                }
            }
            "position" => {
                handle_position(&mut state, &tokens[1..]);
            }
            "go" => {
                handle_go(&state, &tokens[1..]);
            }
            "quit" => {
                break;
            }
            _ => {}
        }
    }
}

fn handle_position(state: &mut UciState, tokens: &[&str]) {
    if tokens.is_empty() {
        return;
    }

    let mut moves_start_idx = None;

    if tokens[0] == "startpos" {
        state.board = Board::startpos();
        if tokens.len() > 1 && tokens[1] == "moves" {
            moves_start_idx = Some(2);
        }
    } else if tokens[0] == "fen" {
        let mut fen_parts = Vec::new();
        let mut idx = 1;
        while idx < tokens.len() && tokens[idx] != "moves" {
            fen_parts.push(tokens[idx]);
            idx += 1;
        }
        let fen_str = fen_parts.join(" ");
        if let Ok(b) = Board::from_fen(&fen_str) {
            state.board = b;
        } else {
            println!("info string Error parsing FEN");
            return;
        }

        if idx < tokens.len() && tokens[idx] == "moves" {
            moves_start_idx = Some(idx + 1);
        }
    }

    if let Some(start) = moves_start_idx {
        for &move_str in &tokens[start..] {
            let legal_moves = state.board.generate_legal_moves();
            let mut found = false;
            for m in legal_moves {
                if m.uci() == move_str {
                    state.board = state.board.make_move(&m);
                    found = true;
                    break;
                }
            }
            if !found {
                println!("info string Invalid move in position command: {}", move_str);
                break;
            }
        }
    }
}

fn handle_go(state: &UciState, tokens: &[&str]) {
    let mut depth = 6i32;

    let mut i = 0;
    while i < tokens.len() {
        if tokens[i] == "depth" && i + 1 < tokens.len() {
            if let Ok(d) = tokens[i + 1].parse::<i32>() {
                depth = d;
            }
            i += 2;
        } else {
            i += 1;
        }
    }

    // 1. Probe Opening Book
    if let Some(book_move) = book::probe_book(&state.board, &state.book_file) {
        println!("info string Book move: {}", book_move.uci());
        println!("bestmove {}", book_move.uci());
        return;
    }

    // 2. Fall back to NNUE Alpha-Beta Search
    let result = search::search(&state.board, depth);
    if let Some(best) = result.best_move {
        println!("bestmove {}", best.uci());
    } else {
        println!("bestmove 0000");
    }
}
