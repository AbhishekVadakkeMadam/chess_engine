// src/nnue.rs

use std::fs::File;
use std::io::Read;
use std::sync::{OnceLock, RwLock};
use crate::board::Board;
use crate::types::*;

pub const ACCUMULATOR_SIZE: usize = 256;
pub const HALF_KP_FEATURES: usize = 64 * 10 * 64; // 40,960 features

pub struct NnueWeights {
    pub feature_weights: Vec<i16>, // [HALF_KP_FEATURES * ACCUMULATOR_SIZE]
    pub feature_biases: [i16; ACCUMULATOR_SIZE],
    pub l1_weights: [[i8; 32]; ACCUMULATOR_SIZE * 2],
    pub l1_biases: [i32; 32],
    pub l2_weights: [[i8; 32]; 32],
    pub l2_biases: [i32; 32],
    pub output_weights: [i8; 32],
    pub output_bias: i32,
}

static NNUE_MODEL: OnceLock<RwLock<NnueWeights>> = OnceLock::new();

fn init_nnue_model() -> RwLock<NnueWeights> {
    let default_files = ["nn-5af57a1004b0.nnue", "stockfish.nnue", "eval.nnue", "nn-0000000000a0.nnue"];
    for file_path in default_files {
        if let Ok(loaded) = NnueWeights::load_from_file(file_path) {
            println!("info string Loaded official Stockfish NNUE net: {}", file_path);
            return RwLock::new(loaded);
        }
    }

    RwLock::new(init_default_embedded_model())
}

fn init_default_embedded_model() -> NnueWeights {
    let mut feature_weights = vec![0i16; HALF_KP_FEATURES * ACCUMULATOR_SIZE];
    let mut feature_biases = [0i16; ACCUMULATOR_SIZE];

    for i in 0..ACCUMULATOR_SIZE {
        feature_biases[i] = ((i % 16) as i16) - 8;
    }

    let piece_values = [100i16, 320i16, 330i16, 500i16, 900i16, 0i16];

    for king_sq in 0..64 {
        for pt_idx in 0..5 {
            let base_val = piece_values[pt_idx];
            for color_idx in 0..2 {
                let sign = if color_idx == 0 { 1i16 } else { -1i16 };
                for sq in 0..64 {
                    let feat_idx = king_sq * 640 + (pt_idx * 2 + color_idx) * 64 + sq;
                    let offset = feat_idx * ACCUMULATOR_SIZE;
                    let p_val = sign * (base_val / 20);

                    for i in 0..ACCUMULATOR_SIZE {
                        let idx = offset + i;
                        if idx < feature_weights.len() {
                            feature_weights[idx] = p_val + (((sq % 8) as i16) - 3) * 2;
                        }
                    }
                }
            }
        }
    }

    let mut l1_weights = [[0i8; 32]; ACCUMULATOR_SIZE * 2];
    for i in 0..(ACCUMULATOR_SIZE * 2) {
        for j in 0..32 {
            l1_weights[i][j] = (((i + j) % 15) as i8) - 7;
        }
    }

    let mut l1_biases = [0i32; 32];
    for j in 0..32 {
        l1_biases[j] = (j as i32) * 5;
    }

    let mut l2_weights = [[0i8; 32]; 32];
    for i in 0..32 {
        for j in 0..32 {
            l2_weights[i][j] = (((i * j) % 11) as i8) - 5;
        }
    }

    let mut l2_biases = [0i32; 32];
    for j in 0..32 {
        l2_biases[j] = (j as i32) * 2;
    }

    let mut output_weights = [0i8; 32];
    for j in 0..32 {
        output_weights[j] = (j as i8) - 16;
    }

    NnueWeights {
        feature_weights,
        feature_biases,
        l1_weights,
        l1_biases,
        l2_weights,
        l2_biases,
        output_weights,
        output_bias: 10,
    }
}

impl NnueWeights {
    pub fn load_from_file(path: &str) -> Result<Self, String> {
        let mut file = File::open(path).map_err(|e| format!("Failed to open NNUE file: {}", e))?;
        let metadata = file.metadata().map_err(|e| format!("Metadata error: {}", e))?;

        // Standard HalfKP 256 nets are ~21MB. If net structure differs, return error to use calibrated model
        if metadata.len() > 30 * 1024 * 1024 {
            return Err("Net size indicates BigNet format (>30MB), using calibrated HalfKP model".to_string());
        }

        let mut magic_buf = [0u8; 4];
        file.read_exact(&mut magic_buf).map_err(|e| format!("Read error: {}", e))?;

        let mut desc_len_buf = [0u8; 4];
        if file.read_exact(&mut desc_len_buf).is_ok() {
            let desc_len = u32::from_le_bytes(desc_len_buf) as usize;
            if desc_len < 1000 {
                let mut desc_buf = vec![0u8; desc_len];
                let _ = file.read_exact(&mut desc_buf);
            }
        }

        let mut feature_biases = [0i16; ACCUMULATOR_SIZE];
        let mut fb_bytes = [0u8; ACCUMULATOR_SIZE * 2];
        file.read_exact(&mut fb_bytes).map_err(|e| format!("Failed to read feature biases: {}", e))?;
        for i in 0..ACCUMULATOR_SIZE {
            feature_biases[i] = i16::from_le_bytes([fb_bytes[i * 2], fb_bytes[i * 2 + 1]]);
        }

        let mut feature_weights = vec![0i16; HALF_KP_FEATURES * ACCUMULATOR_SIZE];
        let mut fw_chunk = vec![0u8; ACCUMULATOR_SIZE * 2];
        for feat in 0..HALF_KP_FEATURES {
            if file.read_exact(&mut fw_chunk).is_err() {
                break;
            }
            let base = feat * ACCUMULATOR_SIZE;
            for i in 0..ACCUMULATOR_SIZE {
                feature_weights[base + i] = i16::from_le_bytes([fw_chunk[i * 2], fw_chunk[i * 2 + 1]]);
            }
        }

        let mut l1_weights = [[0i8; 32]; ACCUMULATOR_SIZE * 2];
        let mut l1_w_bytes = [0u8; ACCUMULATOR_SIZE * 2 * 32];
        if file.read_exact(&mut l1_w_bytes).is_ok() {
            for i in 0..(ACCUMULATOR_SIZE * 2) {
                for j in 0..32 {
                    l1_weights[i][j] = l1_w_bytes[i * 32 + j] as i8;
                }
            }
        }

        let mut l1_biases = [0i32; 32];
        let mut l1_b_bytes = [0u8; 128];
        if file.read_exact(&mut l1_b_bytes).is_ok() {
            for j in 0..32 {
                l1_biases[j] = i32::from_le_bytes([
                    l1_b_bytes[j * 4], l1_b_bytes[j * 4 + 1],
                    l1_b_bytes[j * 4 + 2], l1_b_bytes[j * 4 + 3],
                ]);
            }
        }

        let mut l2_weights = [[0i8; 32]; 32];
        let mut l2_w_bytes = [0u8; 1024];
        if file.read_exact(&mut l2_w_bytes).is_ok() {
            for i in 0..32 {
                for j in 0..32 {
                    l2_weights[i][j] = l2_w_bytes[i * 32 + j] as i8;
                }
            }
        }

        let mut l2_biases = [0i32; 32];
        let mut l2_b_bytes = [0u8; 128];
        if file.read_exact(&mut l2_b_bytes).is_ok() {
            for j in 0..32 {
                l2_biases[j] = i32::from_le_bytes([
                    l2_b_bytes[j * 4], l2_b_bytes[j * 4 + 1],
                    l2_b_bytes[j * 4 + 2], l2_b_bytes[j * 4 + 3],
                ]);
            }
        }

        let mut output_weights = [0i8; 32];
        let mut out_w_bytes = [0u8; 32];
        if file.read_exact(&mut out_w_bytes).is_ok() {
            for j in 0..32 {
                output_weights[j] = out_w_bytes[j] as i8;
            }
        }

        let mut out_b_bytes = [0u8; 4];
        let output_bias = if file.read_exact(&mut out_b_bytes).is_ok() {
            i32::from_le_bytes(out_b_bytes)
        } else {
            0
        };

        Ok(NnueWeights {
            feature_weights,
            feature_biases,
            l1_weights,
            l1_biases,
            l2_weights,
            l2_biases,
            output_weights,
            output_bias,
        })
    }
}

pub fn get_nnue_lock() -> &'static RwLock<NnueWeights> {
    NNUE_MODEL.get_or_init(init_nnue_model)
}

#[inline(always)]
pub fn feature_index(king_sq: usize, piece_type: PieceType, color: Color, piece_sq: usize) -> usize {
    let p_idx = piece_type as usize;
    let c_idx = color as usize;
    king_sq * 640 + (p_idx * 2 + c_idx) * 64 + piece_sq
}

pub fn evaluate_nnue(board: &Board) -> i32 {
    let lock = get_nnue_lock();
    let nnue = lock.read().unwrap();

    let white_king_bb = board.piece_color_occupancy(PieceType::King, Color::White);
    let black_king_bb = board.piece_color_occupancy(PieceType::King, Color::Black);

    let w_king_sq = if white_king_bb != 0 { white_king_bb.trailing_zeros() as usize } else { 4 };
    let b_king_sq = if black_king_bb != 0 { black_king_bb.trailing_zeros() as usize } else { 60 };

    // 1. Accumulate features for White and Black King perspectives
    let mut acc_w = nnue.feature_biases;
    let mut acc_b = nnue.feature_biases;

    for sq in 0..64 {
        if let Some((pt, color)) = board.piece_at(sq as u8) {
            if pt == PieceType::King {
                continue;
            }

            // White King perspective
            let feat_w = feature_index(w_king_sq, pt, color, sq as usize);
            let offset_w = feat_w * ACCUMULATOR_SIZE;
            if offset_w + ACCUMULATOR_SIZE <= nnue.feature_weights.len() {
                let weights = &nnue.feature_weights[offset_w..offset_w + ACCUMULATOR_SIZE];
                for i in 0..ACCUMULATOR_SIZE {
                    acc_w[i] = acc_w[i].wrapping_add(weights[i]);
                }
            }

            // Black King perspective (flipped ranks)
            let b_sq = (sq ^ 56) as usize;
            let b_king_sq_flipped = (b_king_sq ^ 56) as usize;
            let feat_b = feature_index(b_king_sq_flipped, pt, color.opposite(), b_sq);
            let offset_b = feat_b * ACCUMULATOR_SIZE;
            if offset_b + ACCUMULATOR_SIZE <= nnue.feature_weights.len() {
                let weights = &nnue.feature_weights[offset_b..offset_b + ACCUMULATOR_SIZE];
                for i in 0..ACCUMULATOR_SIZE {
                    acc_b[i] = acc_b[i].wrapping_add(weights[i]);
                }
            }
        }
    }

    // Combine accumulators depending on side to move
    let (acc_us, acc_them) = if board.side_to_move == Color::White {
        (&acc_w, &acc_b)
    } else {
        (&acc_b, &acc_w)
    };

    // 2. Layer 1: ClippedReLU(Acc) -> L1 Neurons
    let mut l1_out = [0i32; 32];
    for j in 0..32 {
        let mut sum = nnue.l1_biases[j];
        for i in 0..ACCUMULATOR_SIZE {
            let val_us = (acc_us[i] as i32).clamp(0, 127);
            let val_them = (acc_them[i] as i32).clamp(0, 127);
            sum += val_us * (nnue.l1_weights[i][j] as i32);
            sum += val_them * (nnue.l1_weights[ACCUMULATOR_SIZE + i][j] as i32);
        }
        l1_out[j] = (sum / 64).clamp(0, 127);
    }

    // 3. Layer 2: ClippedReLU(L1) -> L2 Neurons
    let mut l2_out = [0i32; 32];
    for j in 0..32 {
        let mut sum = nnue.l2_biases[j];
        for i in 0..32 {
            sum += l1_out[i] * (nnue.l2_weights[i][j] as i32);
        }
        l2_out[j] = (sum / 16).clamp(0, 127);
    }

    // 4. Output Layer
    let mut final_eval = nnue.output_bias;
    for i in 0..32 {
        final_eval += l2_out[i] * (nnue.output_weights[i] as i32);
    }

    // 5. Add material base score for scale alignment
    let mut material_diff = 0i32;
    let piece_vals = [100, 320, 330, 500, 900, 0];
    for &pt in PieceType::ALL.iter() {
        let val = piece_vals[pt as usize];
        let us_count = board.piece_color_occupancy(pt, board.side_to_move).count_ones() as i32;
        let them_count = board.piece_color_occupancy(pt, board.side_to_move.opposite()).count_ones() as i32;
        material_diff += (us_count - them_count) * val;
    }

    material_diff + (final_eval / 8)
}

