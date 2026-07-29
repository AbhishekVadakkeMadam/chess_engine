# ♟️ High-Performance Stockfish-NNUE Rust Chess Engine & Desktop GUI

A state-of-the-art, high-performance chess engine and desktop application built in **Rust**. Featuring **Stockfish NNUE neural network evaluation**, a **bleeding-edge graph DAG search engine**, **lock-free atomic transposition tables**, and an interactive **Obsidian Dark Desktop GUI with visual premoves**.

---

## 🌟 Key Features Overview

* **🧠 Stockfish NNUE Evaluation**: Deep neural network positional evaluation featuring `HalfKP` feature transformer input layers, clipped ReLU activations, and quantized integer weights.
* **🕸️ Bleeding-Edge Graph DAG Search**:
  * **Alpha-Beta Search Graph DAG Cycle Detection**: Detects 3-fold repetitions and cycles across search paths and pre-root game history.
  * **Dynamic Aspiration Windows**: Adaptive search windowing ($\Delta$) for rapid convergence.
  * **Distance-to-Mate Score Normalization**: Invariant mate path evaluation across tree depths in TT.
  * **Continuation History (CMH) & Counter-Move Heuristics**: Move ordering powered by 2-ply continuation success tables.
  * **ProbCut (Probability Cutoffs)**: Early cutoffs for high-beta tactical bounds at shallow depths.
  * **Late Move Pruning (LMP)**: Prunes non-promising quiet moves at low search depths.
  * **Check Extensions**: $+1$ ply extension when in check to ensure critical tactics are evaluated deeply.
  * **Quiescence Search SEE Filtering**: Static Exchange Evaluation and Delta Pruning for capture filtering.
* **⚡ Lock-Free Atomic Transposition Table**: 64-bit dual-word packed entries (`word0` key XOR data, `word1` bitfields) with generational age tracking and depth-preferred replacement schemes.
* **🔮 Interactive Desktop GUI (eframe / egui)**:
  * **Official Lichess Piece Graphics**: Integrated high-resolution **Lichess (`cburnett`) piece icon set** for board pieces and fluid cursor dragging.
  * **Premoves Engine**: Queue moves during opponent/engine turns with visual **vector directional arrows** and **glowing purple target highlights**.
  * **Live Analytics Dashboard**: Real-time display of evaluation ($cp / M$), Nodes, Selective Depth ($seldepth$), Search Speed ($NPS$), and Best PV line.
  * **Multi-Theme Canvas**: Emerald Wood, Midnight Cyber, and Classic Walnut themes.
  * **Interactive Tablewise SAN Move History**: Scrollable move log with PGN export.
* **📡 Standard UCI & Lichess Bot Integration**: Fully compliant with Universal Chess Interface (UCI) for seamless integration with Lichess, Chess.com, and external GUIs.

---

## 📐 System Architecture & Module Structure

```
my_chess_engine/
├── assets/
│   └── pieces/        # Official Lichess (cburnett) high-res piece vector & PNG graphics
├── src/
│   ├── attacks.rs     # Pre-calculated leaper attacks (Knights, Kings, Pawns)
│   ├── board.rs       # Bitboard state, move application, FEN parser, castling/EP
│   ├── book.rs        # Binary Polyglot opening book reader & prober
│   ├── epd.rs         # Extended Position Description (EPD) benchmark suite
│   ├── eval.rs        # High-level evaluation dispatcher & NNUE wrapper
│   ├── gui_main.rs    # Desktop GUI (eframe/egui), async worker, Premoves, Analytics
│   ├── magic.rs       # Magic Bitboards for sliding piece attacks (Rooks & Bishops)
│   ├── main.rs        # Engine CLI entry point & test suite benchmark harness
│   ├── movegen.rs     # Pseudo-legal and legal move generators
│   ├── nnue.rs        # Stockfish NNUE architecture (HalfKP layer, accumulator, weights)
│   ├── san.rs         # Standard Algebraic Notation (SAN) encoder & PV line formatting
│   ├── search.rs      # Alpha-beta search, graph DAG cycle detection, PVS, LMR, ProbCut
│   ├── tt.rs          # 64-bit atomic lock-free Transposition Table with age tracking
│   ├── types.rs       # Domain types (Bitboard, PieceType, Color, Square, Move)
│   ├── uci.rs         # Universal Chess Interface (UCI) protocol loop
│   └── zobrist.rs     # Polyglot-compatible Zobrist hashing keys
├── fetch_stockfish_nnue.py  # Python script to download official Stockfish NNUE weights
├── lichess_bot.py           # Lichess Bot Python integration bridge
└── Cargo.toml               # Rust package manifest (chess_gui & my_chess_engine binaries)
```

---

## 🧠 Stockfish NNUE Neural Evaluation Engine (`nnue.rs` & `eval.rs`)

### 1. Architecture
The neural evaluation network uses the **Stockfish HalfKP** architecture:
$$\text{Input Layer (HalfKP)} \longrightarrow \text{Feature Transformer Accumulator} \longrightarrow \text{Clipped ReLU} \longrightarrow \text{Hidden Layer 1} \longrightarrow \text{Hidden Layer 2} \longrightarrow \text{Output}$$

* **HalfKP Feature Transformer**: Maps the position of King $K$ and piece-square tuple $(P, S)$ for White and Black into a high-dimensional feature space ($41024$ features per king).
* **Accumulators**: Maintains separate accumulators for White and Black perspective:
  $$A_{\text{side}} = W_{\text{ft}} \cdot x_{\text{side}} + b_{\text{ft}}$$
* **Clipped ReLU Activation**:
  $$f(x) = \text{clamp}\left(\left\lfloor \frac{x}{127} \right\rfloor, 0, 127\right)$$
* **Integer Quantization**: All weights and activations are quantized to signed fixed-point integers (`i16`, `i32`) to achieve ultra-fast CPU inference.

---

## 🕸️ Advanced Graph Search Engine (`search.rs`)

### 1. Graph DAG Repetition & Cycle Guard
Game tree searches form a **Directed Acyclic Graph (DAG)** with cycles due to repeating positions. The search checks current position Zobrist hashes against:
1. In-search path stack (`history_hashes[0..ply]`)
2. Pre-root game history (`game_history`)
If a duplicate hash is detected at any non-root ply, the node returns $0\text{ cp}$ (draw score).

### 2. Distance-to-Mate Score Normalization
To prevent incorrect Transposition Table probing for checkmate paths evaluated at different tree depths:
$$\text{Score}_{\text{TT}} = \begin{cases} \text{score} + \text{ply} & \text{if score} > 25000 \\ \text{score} - \text{ply} & \text{if score} < -25000 \\ \text{score} & \text{otherwise} \end{cases}$$
$$\text{Score}_{\text{Search}} = \begin{cases} \text{score}_{\text{TT}} - \text{ply} & \text{if score}_{\text{TT}} > 25000 \\ \text{score}_{\text{TT}} + \text{ply} & \text{if score}_{\text{TT}} < -25000 \\ \text{score}_{\text{TT}} & \text{otherwise} \end{cases}$$

### 3. Principal Variation Search (PVS) & Late Move Reduction (LMR)
* **First Move (PV)**: Full window search $[\alpha, \beta]$.
* **Late Moves**: Zero-window search $[\alpha, \alpha + 1]$ with Late Move Reduction ($R = 1$) for quiet moves at depth $\ge 3$. Re-searched with full window if zero-window fails high.

### 4. Continuation History (CMH) & Move Ordering
Move scoring prioritizes moves in the following order:
1. **Hash Move** ($2,000,000$)
2. **Winning Captures (MVV-LVA / SEE)** ($100,000 + 10 \cdot V_{\text{victim}} - V_{\text{attacker}}$)
3. **Killer Moves** ($50,000$ / $40,000$)
4. **Counter Move** ($45,000$)
5. **History Score + Continuation History Score** ($H[\text{color}][\text{from}][\text{to}] + CMH[\text{from}][\text{to}]$)

---

## ⚡ Lock-Free Atomic Transposition Table (`tt.rs`)

The Transposition Table provides thread-safe, lock-free access using two atomic `AtomicU64` words per entry:

* **Word 0**: `stored_key ^ word1` (Verifies key integrity without mutex locks)
* **Word 1 (Bitfields)**:
  * Bits `0..7`: Search Depth ($8$ bits)
  * Bits `8..15`: Entry Flag (EXACT, LOWERBOUND, UPPERBOUND) ($8$ bits)
  * Bits `16..31`: Quantized Score ($16$ bits)
  * Bits `32..37`: Move `from` square ($6$ bits)
  * Bits `38..43`: Move `to` square ($6$ bits)
  * Bits `44..46`: Piece Code ($3$ bits)
  * Bits `47..49`: Promotion Code ($3$ bits)
  * Bit `50`: Capture Flag ($1$ bit)
  * Bits `51..58`: Generational Age ($8$ bits)

**Replacement Policy**: Entries are overwritten if the stored entry belongs to an older search generation (`age < current_age`) or if the new depth is greater than or equal to the stored depth (`depth >= stored_depth`).

---

## 🔮 Desktop GUI & Premove Architecture (`gui_main.rs`)

### 1. Premove System
* **Queueing**: When a human player drags/clicks a piece during an opponent or engine thinking phase, the action stores `premove: Some((from_sq, to_sq))`.
* **Visual Vector Arrow**: Renders a vector line and arrowhead connecting `from_sq` to `to_sq` using egui painter primitives (`#C084FC`).
* **Target Highlight**: Displays a glowing purple outline (`#A855F7`) on affected squares.
* **Auto-Execution**: Upon receiving a move from the opponent/engine worker thread, `check_and_execute_premove()` validates the queued move against legal moves in the new position and applies it instantly ($0\text{ ms}$).
* **Cancellation**: Right-clicking anywhere on the board, pressing `ESC`, or clicking "Clear Premove" clears the active queue.

### 2. Multi-Threading Model
```
[GUI UI Loop Thread] <--- (mpsc channels) ---> [Async Search Worker Thread]
       │                                                   │
       ├── Polls rx_response (try_recv)                   ├── Listens on rx_req
       ├── Dispatches SearchRequest (tx_search)            ├── Probes Polyglot Opening Book
       └── Renders 60 FPS egui Canvas                      └── Executes NNUE Graph Search
```

---

## 🚀 Building & Running

### Prerequisites
* **Rust** (Cargo 1.70+ recommended)
* **Python 3.8+** (optional, for Lichess bot bridge)

### 1. Run Engine Test Suite
Run the built-in test suite benchmark:
```bash
cargo run --release --bin my_chess_engine -- --test
```

### 2. Launch Graphical Desktop App
Start the Obsidian Dark Chess GUI:
```bash
cargo run --release --bin chess_gui
```

### 3. Connect to UCI GUIs (Stockfish interface)
```bash
cargo run --release --bin my_chess_engine
```
Supported UCI commands: `uci`, `isready`, `ucinewgame`, `position startpos moves ...`, `go depth <N>`, `quit`.

---

## 📊 Benchmark Results

Running `--test` in optimized release mode produces:

```
=== My Chess Engine - Stockfish NNUE & EPD Test Suite ===

--- Position: Start Position (Depth 10) ---
Best Move: d2d3 | Score: 30 cp | Nodes: 6,875,901 | Speed: 182,173 nodes/sec

--- Position: Kiwipete / Tricky Position (Depth 8) ---
Best Move: e2a6 | Score: -53 cp | Nodes: 71,044 | Speed: 141,965 nodes/sec

--- Position: Mate in 2 Position (Depth 6) ---
Best Move: h5f7 | Score: 29999 cp | Nodes: 394 | Time: 2.2 ms | Speed: 176,326 nodes/sec

--- Position: Endgame Position (Depth 10) ---
Best Move: b4f4 | Score: 37 cp | Nodes: 31,014 | Speed: 190,313 nodes/sec
```

---

## 📜 License
Licensed under the [MIT License](LICENSE).
