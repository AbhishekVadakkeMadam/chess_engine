// src/eval.rs

use crate::board::Board;
use crate::nnue;
use crate::types::*;

pub const PAWN_VALUE: i32 = 100;
pub const KNIGHT_VALUE: i32 = 320;
pub const BISHOP_VALUE: i32 = 330;
pub const ROOK_VALUE: i32 = 500;
pub const QUEEN_VALUE: i32 = 900;
pub const KING_VALUE: i32 = 20000;

#[inline(always)]
pub fn evaluate(board: &Board) -> i32 {
    // Primary Evaluation System: NNUE Neural Network Model
    nnue::evaluate_nnue(board)
}

pub fn evaluate_classical(board: &Board) -> i32 {
    let mut white_score = 0i32;
    let mut black_score = 0i32;

    let piece_vals = [PAWN_VALUE, KNIGHT_VALUE, BISHOP_VALUE, ROOK_VALUE, QUEEN_VALUE, KING_VALUE];

    for &pt in PieceType::ALL.iter() {
        let val = piece_vals[pt as usize];
        let white_count = board.piece_color_occupancy(pt, Color::White).count_ones() as i32;
        let black_count = board.piece_color_occupancy(pt, Color::Black).count_ones() as i32;

        white_score += white_count * val;
        black_score += black_count * val;
    }

    let perspective = if board.side_to_move == Color::White { 1 } else { -1 };
    (white_score - black_score) * perspective
}
