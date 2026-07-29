// src/search.rs

use crate::board::Board;
use crate::eval;
use crate::tt::{TranspositionTable, TT_EXACT, TT_LOWERBOUND, TT_UPPERBOUND};
use crate::types::*;
use crate::zobrist;
use std::sync::OnceLock;

pub const MATE_SCORE: i32 = 30000;
pub const INFINITY: i32 = 50000;
pub const MAX_PLY: usize = 64;

#[derive(Debug, Clone)]
pub struct SearchResult {
    pub best_move: Option<Move>,
    pub score: i32,
    pub nodes: u64,
    pub seldepth: usize,
    pub pv: Vec<Move>,
}

static GLOBAL_TT: OnceLock<TranspositionTable> = OnceLock::new();

pub fn get_tt() -> &'static TranspositionTable {
    GLOBAL_TT.get_or_init(|| TranspositionTable::new(64)) // 64 MB Transposition Table
}

pub struct SearchContext {
    pub killer_moves: [[Option<Move>; 2]; MAX_PLY],
    pub counter_moves: [[Option<Move>; 64]; 64], // [From][To] -> Refutation Move
    pub history_table: [[[i32; 64]; 64]; 2],    // [Color][From][To]
    pub continuation_history: [[i32; 64]; 64],   // [From][To] -> Continuation History
    pub history_hashes: [u64; MAX_PLY],         // Graph DAG path hashes for in-search cycle detection
    pub nodes: u64,
    pub seldepth: usize,
}

impl SearchContext {
    pub fn new() -> Self {
        Self {
            killer_moves: [[None; 2]; MAX_PLY],
            counter_moves: [[None; 64]; 64],
            history_table: [[[0; 64]; 64]; 2],
            continuation_history: [[0; 64]; 64],
            history_hashes: [0; MAX_PLY],
            nodes: 0,
            seldepth: 0,
        }
    }

    pub fn record_killer(&mut self, ply: usize, m: Move) {
        if ply < MAX_PLY && !m.is_capture {
            if self.killer_moves[ply][0] != Some(m) {
                self.killer_moves[ply][1] = self.killer_moves[ply][0];
                self.killer_moves[ply][0] = Some(m);
            }
        }
    }

    pub fn record_countermove(&mut self, prev_move: Option<Move>, m: Move) {
        if let Some(prev) = prev_move {
            if !m.is_capture {
                self.counter_moves[prev.from as usize][prev.to as usize] = Some(m);
            }
        }
    }

    pub fn record_history(&mut self, color: Color, m: Move, depth: i32) {
        if !m.is_capture {
            let c_idx = color as usize;
            let bonus = depth * depth;
            self.history_table[c_idx][m.from as usize][m.to as usize] += bonus;
            self.continuation_history[m.from as usize][m.to as usize] += bonus;
        }
    }
}

#[inline(always)]
fn score_to_tt(score: i32, ply: usize) -> i16 {
    if score > MATE_SCORE - 1000 {
        (score + ply as i32) as i16
    } else if score < -MATE_SCORE + 1000 {
        (score - ply as i32) as i16
    } else {
        score.clamp(-32000, 32000) as i16
    }
}

#[inline(always)]
fn score_from_tt(score: i16, ply: usize) -> i32 {
    let s = score as i32;
    if s > MATE_SCORE - 1000 {
        s - ply as i32
    } else if s < -MATE_SCORE + 1000 {
        s + ply as i32
    } else {
        s
    }
}

#[inline(always)]
fn mvv_lva(board: &Board, m: &Move) -> i32 {
    if m.is_capture {
        let victim_val = if m.is_en_passant {
            eval::PAWN_VALUE
        } else if let Some((pt, _)) = board.piece_at(m.to) {
            match pt {
                PieceType::Pawn => eval::PAWN_VALUE,
                PieceType::Knight => eval::KNIGHT_VALUE,
                PieceType::Bishop => eval::BISHOP_VALUE,
                PieceType::Rook => eval::ROOK_VALUE,
                PieceType::Queen => eval::QUEEN_VALUE,
                PieceType::King => eval::KING_VALUE,
            }
        } else {
            0
        };

        let attacker_val = match m.piece {
            PieceType::Pawn => eval::PAWN_VALUE,
            PieceType::Knight => eval::KNIGHT_VALUE,
            PieceType::Bishop => eval::BISHOP_VALUE,
            PieceType::Rook => eval::ROOK_VALUE,
            PieceType::Queen => eval::QUEEN_VALUE,
            PieceType::King => eval::KING_VALUE,
        };

        100000 + 10 * victim_val - attacker_val
    } else if let Some(promo) = m.promotion {
        match promo {
            PieceType::Queen => 90000,
            PieceType::Rook => 50000,
            PieceType::Bishop => 30000,
            PieceType::Knight => 30000,
            _ => 10000,
        }
    } else {
        0
    }
}

fn score_move(
    board: &Board,
    ctx: &SearchContext,
    m: &Move,
    tt_move: Option<Move>,
    prev_move: Option<Move>,
    ply: usize,
) -> i32 {
    if Some(*m) == tt_move {
        return 2_000_000;
    }

    if m.is_capture {
        return mvv_lva(board, m);
    }

    let ply_idx = ply.min(MAX_PLY - 1);
    if ctx.killer_moves[ply_idx][0] == Some(*m) {
        return 50_000;
    }
    if ctx.killer_moves[ply_idx][1] == Some(*m) {
        return 40_000;
    }

    if let Some(prev) = prev_move {
        if ctx.counter_moves[prev.from as usize][prev.to as usize] == Some(*m) {
            return 45_000;
        }
    }

    let c_idx = board.side_to_move as usize;
    let hist = ctx.history_table[c_idx][m.from as usize][m.to as usize];
    let cont_hist = ctx.continuation_history[m.from as usize][m.to as usize];
    hist + cont_hist
}

fn sort_moves(
    board: &Board,
    ctx: &SearchContext,
    moves: &mut [Move],
    tt_move: Option<Move>,
    prev_move: Option<Move>,
    ply: usize,
) {
    moves.sort_by_key(|m| -score_move(board, ctx, m, tt_move, prev_move, ply));
}

pub fn quiescence(board: &Board, mut alpha: i32, beta: i32, ctx: &mut SearchContext) -> i32 {
    ctx.nodes += 1;

    let stand_pat = eval::evaluate(board);
    if stand_pat >= beta {
        return beta;
    }
    if stand_pat > alpha {
        alpha = stand_pat;
    }

    let legal_moves = board.generate_legal_moves();
    let mut captures: Vec<Move> = legal_moves
        .into_iter()
        .filter(|m| m.is_capture)
        .filter(|m| {
            let victim_val = if m.is_en_passant {
                eval::PAWN_VALUE
            } else if let Some((pt, _)) = board.piece_at(m.to) {
                match pt {
                    PieceType::Pawn => eval::PAWN_VALUE,
                    PieceType::Knight => eval::KNIGHT_VALUE,
                    PieceType::Bishop => eval::BISHOP_VALUE,
                    PieceType::Rook => eval::ROOK_VALUE,
                    PieceType::Queen => eval::QUEEN_VALUE,
                    PieceType::King => eval::KING_VALUE,
                }
            } else {
                0
            };
            m.promotion.is_some() || (stand_pat + victim_val + 200 >= alpha)
        })
        .collect();

    sort_moves(board, ctx, &mut captures, None, None, 0);

    for m in captures {
        let next_board = board.make_move(&m);
        let score = -quiescence(&next_board, -beta, -alpha, ctx);

        if score >= beta {
            return beta;
        }
        if score > alpha {
            alpha = score;
        }
    }

    alpha
}

pub fn alpha_beta(
    board: &Board,
    mut depth: i32,
    ply: usize,
    mut alpha: i32,
    beta: i32,
    prev_move: Option<Move>,
    ctx: &mut SearchContext,
    game_history: &[u64],
) -> i32 {
    ctx.nodes += 1;
    if ply > ctx.seldepth {
        ctx.seldepth = ply;
    }

    let is_root = ply == 0;
    let in_check = board.is_in_check(board.side_to_move);
    let tt = get_tt();

    let hash_key = zobrist::get_polyglot_hash(board);

    // 1. Graph DAG Repetition & Cycle Guard
    // Check against pre-root game history
    if !is_root && game_history.iter().any(|&k| k == hash_key) {
        return 0; // Graph draw score
    }
    // Check against in-search path history
    if !is_root && ply < MAX_PLY {
        for i in 0..ply {
            if ctx.history_hashes[i] == hash_key {
                return 0; // Graph cycle draw score
            }
        }
    }
    if ply < MAX_PLY {
        ctx.history_hashes[ply] = hash_key;
    }

    // 2. Probe Transposition Table
    let tt_entry = tt.probe(hash_key);
    let mut tt_move = None;

    if let Some(entry) = tt_entry {
        tt_move = Some(entry.best_move);
        if !is_root && entry.depth >= (depth as u8) {
            let score = score_from_tt(entry.score, ply);
            if entry.flag == TT_EXACT {
                return score;
            } else if entry.flag == TT_LOWERBOUND && score >= beta {
                return beta;
            } else if entry.flag == TT_UPPERBOUND && score <= alpha {
                return alpha;
            }
        }
    }

    // 3. Check Extensions (Graph Search Depth Extension)
    if in_check && ply < MAX_PLY {
        depth += 1;
    }

    if depth <= 0 {
        return quiescence(board, alpha, beta, ctx);
    }

    let static_eval = eval::evaluate(board);

    // 4. ProbCut (Probability Cutoff)
    if !is_root && !in_check && depth >= 5 && beta.abs() < MATE_SCORE - 1000 {
        let probcut_beta = beta + 150;
        let probcut_depth = depth - 4;
        let score = alpha_beta(
            board,
            probcut_depth,
            ply,
            probcut_beta - 1,
            probcut_beta,
            prev_move,
            ctx,
            game_history,
        );
        if score >= probcut_beta {
            return beta;
        }
    }

    // 5. Reverse Futility Pruning (Static Null Move Pruning)
    if !is_root && !in_check && depth <= 6 {
        let rfp_margin = 80 * depth;
        if static_eval - rfp_margin >= beta {
            return static_eval;
        }
    }

    // 6. Null Move Pruning (NMP)
    if !is_root && !in_check && depth >= 3 {
        let non_pawn = (board.colors[board.side_to_move as usize]
            & !board.pieces[PieceType::Pawn as usize]
            & !board.pieces[PieceType::King as usize])
            != 0;

        if non_pawn {
            let mut null_board = board.clone();
            null_board.side_to_move = board.side_to_move.opposite();
            null_board.en_passant = None;

            let reduction = 3 + depth / 4 + ((static_eval - beta) / 200).max(0);
            let null_score = -alpha_beta(
                &null_board,
                depth - 1 - reduction,
                ply + 1,
                -beta,
                -beta + 1,
                None,
                ctx,
                game_history,
            );

            if null_score >= beta {
                return beta; // Prune branch!
            }
        }
    }

    // 7. Futility Pruning (FP) & Singular Extensions Check
    let futility_pruning_eligible = !is_root && !in_check && depth <= 2;

    let mut legal_moves = board.generate_legal_moves();
    if legal_moves.is_empty() {
        if in_check {
            return -MATE_SCORE + (ply as i32); // Distance-to-mate score
        } else {
            return 0; // Stalemate
        }
    }

    sort_moves(board, ctx, &mut legal_moves, tt_move, prev_move, ply);

    let alpha_orig = alpha;
    let mut best_move = None;
    let mut best_score = -INFINITY;

    let lmp_limit = 3 + depth * depth;

    for (move_idx, m) in legal_moves.into_iter().enumerate() {
        // Late Move Pruning (LMP) for quiet moves at low depth
        if !is_root && !in_check && depth <= 4 && !m.is_capture && m.promotion.is_none() {
            if move_idx >= lmp_limit as usize {
                continue;
            }
        }

        // Futility Pruning check for quiet moves
        if futility_pruning_eligible && !m.is_capture && m.promotion.is_none() {
            let futility_margin = 150 * depth;
            if static_eval + futility_margin < alpha {
                continue; // Skip futile quiet move
            }
        }

        let next_board = board.make_move(&m);

        // 8. Principal Variation Search (PVS) & Late Move Reduction (LMR)
        let score = if move_idx == 0 {
            // Full window search for first move (PV move)
            -alpha_beta(
                &next_board,
                depth - 1,
                ply + 1,
                -beta,
                -alpha,
                Some(m),
                ctx,
                game_history,
            )
        } else {
            // Apply Late Move Reduction (LMR) for late quiet moves
            let mut reduction = 0;
            if depth >= 3
                && move_idx >= 4
                && !m.is_capture
                && m.promotion.is_none()
                && !next_board.is_in_check(next_board.side_to_move)
            {
                reduction = 1;
            }

            // Zero-window search
            let mut s = -alpha_beta(
                &next_board,
                depth - 1 - reduction,
                ply + 1,
                -alpha - 1,
                -alpha,
                Some(m),
                ctx,
                game_history,
            );

            // Re-search with full window if zero-window fails high
            if s > alpha && (reduction > 0 || s < beta) {
                s = -alpha_beta(
                    &next_board,
                    depth - 1,
                    ply + 1,
                    -beta,
                    -alpha,
                    Some(m),
                    ctx,
                    game_history,
                );
            }
            s
        };

        if score > best_score {
            best_score = score;
            best_move = Some(m);
        }

        if score > alpha {
            alpha = score;
            if alpha >= beta {
                ctx.record_killer(ply, m);
                ctx.record_countermove(prev_move, m);
                ctx.record_history(board.side_to_move, m, depth);
                break; // Beta cutoff!
            }
        }
    }

    // 9. Store Search Result in Transposition Table with Normalized Mate Score
    let flag = if best_score >= beta {
        TT_LOWERBOUND
    } else if best_score > alpha_orig {
        TT_EXACT
    } else {
        TT_UPPERBOUND
    };

    if let Some(bm) = best_move {
        let tt_score = score_to_tt(best_score, ply);
        tt.store(hash_key, depth as u8, flag, tt_score, bm);
    }

    best_score
}

pub fn search_with_history(board: &Board, depth: i32, game_history: &[u64]) -> SearchResult {
    let tt = get_tt();
    tt.new_search();

    let mut ctx = SearchContext::new();
    let mut best_move = None;
    let mut best_score = -INFINITY;

    let root_hash = zobrist::get_polyglot_hash(board);

    // Iterative Deepening with Dynamic Aspiration Windows
    for d in 1..=depth {
        let score = if d >= 4 {
            let mut delta = 25;
            let mut alpha = (best_score - delta).max(-INFINITY);
            let mut beta = (best_score + delta).min(INFINITY);

            loop {
                let s = alpha_beta(board, d, 0, alpha, beta, None, &mut ctx, game_history);
                if s <= alpha {
                    alpha = (alpha - delta).max(-INFINITY);
                    delta *= 2;
                } else if s >= beta {
                    beta = (beta + delta).min(INFINITY);
                    delta *= 2;
                } else {
                    break s;
                }
                if alpha == -INFINITY && beta == INFINITY {
                    break alpha_beta(board, d, 0, -INFINITY, INFINITY, None, &mut ctx, game_history);
                }
            }
        } else {
            alpha_beta(board, d, 0, -INFINITY, INFINITY, None, &mut ctx, game_history)
        };

        best_score = score;

        if let Some(entry) = get_tt().probe(root_hash) {
            best_move = Some(entry.best_move);
        }
    }

    // Extract Principal Variation (PV) line from Transposition Table Graph
    let mut pv = Vec::new();
    let mut curr_board = board.clone();
    let mut depth_limit = depth;

    while depth_limit > 0 {
        let curr_hash = zobrist::get_polyglot_hash(&curr_board);
        if let Some(entry) = get_tt().probe(curr_hash) {
            let m = entry.best_move;
            let legal = curr_board.generate_legal_moves();
            if legal.contains(&m) {
                pv.push(m);
                curr_board = curr_board.make_move(&m);
                depth_limit -= 1;
            } else {
                break;
            }
        } else {
            break;
        }
    }

    SearchResult {
        best_move,
        score: best_score,
        nodes: ctx.nodes,
        seldepth: ctx.seldepth,
        pv,
    }
}

pub fn search(board: &Board, depth: i32) -> SearchResult {
    search_with_history(board, depth, &[])
}

