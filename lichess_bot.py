#!/usr/bin/env python3
"""
Lichess Bot Bridge for Rust UCI Engine (my_chess_engine)
Connects my_chess_engine to Lichess via the official Lichess Bot API.
"""

import sys
import os
import json
import time
import subprocess
import threading
import urllib.request
import urllib.error
import argparse

LICHESS_API_BASE = "https://lichess.org/api"

class UciEngine:
    def __init__(self, engine_path):
        self.engine_path = engine_path
        self.process = subprocess.Popen(
            [self.engine_path],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            text=True,
            bufsize=1
        )
        self.send("uci")
        self.wait_for("uciok")
        self.send("isready")
        self.wait_for("readyok")

    def send(self, command):
        if self.process.poll() is None:
            self.process.stdin.write(command + "\n")
            self.process.stdin.flush()

    def wait_for(self, expected_prefix):
        while True:
            line = self.process.stdout.readline()
            if not line:
                break
            line = line.strip()
            if line.startswith(expected_prefix):
                return line

    def get_best_move(self, fen, moves, depth=6, wtime=None, btime=None):
        if fen and fen != "startpos":
            pos_cmd = f"position fen {fen}"
        else:
            pos_cmd = "position startpos"

        if moves:
            pos_cmd += f" moves {' '.join(moves)}"

        self.send(pos_cmd)

        go_cmd = f"go depth {depth}"
        if wtime is not None and btime is not None:
            go_cmd += f" wtime {wtime} btime {btime}"

        self.send(go_cmd)

        while True:
            line = self.process.stdout.readline()
            if not line:
                break
            line = line.strip()
            if line.startswith("bestmove"):
                parts = line.split()
                if len(parts) >= 2:
                    return parts[1]
                break
        return None

    fn_close = lambda self: self.close()
    def close(self):
        if self.process.poll() is None:
            self.send("quit")
            try:
                self.process.wait(timeout=2)
            except Exception:
                self.process.kill()


def lichess_request(url, token, data=None, method=None):
    headers = {
        "Authorization": f"Bearer {token}",
        "User-Agent": "MyChessEngine-LichessBot/1.0"
    }
    if data is not None and isinstance(data, dict):
        encoded_data = urllib.parse.urlencode(data).encode("utf-8")
        req = urllib.request.Request(url, data=encoded_data, headers=headers, method=method or "POST")
    else:
        req = urllib.request.Request(url, headers=headers, method=method or "GET")
    return urllib.request.urlopen(req)


def get_account_info(token):
    try:
        res = lichess_request(f"{LICHESS_API_BASE}/account", token)
        data = json.loads(res.read().decode("utf-8"))
        return data
    except Exception as e:
        print(f"[ERROR] Failed to fetch account info: {e}")
        return None


def accept_challenge(challenge_id, token):
    url = f"{LICHESS_API_BASE}/challenge/{challenge_id}/accept"
    try:
        lichess_request(url, token, data={}, method="POST")
        print(f"[BOT] Accepted challenge: {challenge_id}")
    except Exception as e:
        print(f"[ERROR] Failed to accept challenge {challenge_id}: {e}")


fn_handle_game = lambda game_id, bot_id, engine_path, token, depth: handle_game(game_id, bot_id, engine_path, token, depth)

def handle_game(game_id, bot_id, engine_path, token, depth):
    print(f"\n[GAME] Starting game {game_id}...")
    engine = UciEngine(engine_path)

    url = f"{LICHESS_API_BASE}/bot/game/stream/{game_id}"
    req = urllib.request.Request(url, headers={"Authorization": f"Bearer {token}"})

    try:
        response = urllib.request.urlopen(req)
        my_color = None
        initial_fen = "startpos"

        for raw_line in response:
            line = raw_line.decode("utf-8").strip()
            if not line:
                continue

            event = json.loads(line)
            event_type = event.get("type")

            if event_type == "gameFull":
                white_id = event["white"].get("id", "").lower()
                black_id = event["black"].get("id", "").lower()
                my_color = "white" if white_id == bot_id.lower() else "black"
                initial_fen = event.get("initialFen", "startpos")
                print(f"[GAME] Playing as {my_color.upper()} vs {black_id if my_color == 'white' else white_id}")

                state = event["state"]
                moves = state.get("moves", "").split()
                moves = [m for m in moves if m]

                is_my_turn = (len(moves) % 2 == 0 and my_color == "white") or (len(moves) % 2 == 1 and my_color == "black")
                if is_my_turn and state.get("status") == "started":
                    wtime = state.get("wtime")
                    btime = state.get("btime")
                    best_move = engine.get_best_move(initial_fen, moves, depth, wtime, btime)
                    if best_move and best_move != "0000":
                        print(f"[GAME] Engine playing move: {best_move}")
                        move_url = f"{LICHESS_API_BASE}/bot/game/{game_id}/move/{best_move}"
                        lichess_request(move_url, token, data={}, method="POST")

            elif event_type == "gameState":
                status = event.get("status")
                if status != "started":
                    print(f"[GAME] Game ended with status: {status}")
                    break

                moves = event.get("moves", "").split()
                moves = [m for m in moves if m]

                is_my_turn = (len(moves) % 2 == 0 and my_color == "white") or (len(moves) % 2 == 1 and my_color == "black")
                if is_my_turn:
                    wtime = event.get("wtime")
                    btime = event.get("btime")
                    best_move = engine.get_best_move(initial_fen, moves, depth, wtime, btime)
                    if best_move and best_move != "0000":
                        print(f"[GAME] Engine playing move: {best_move}")
                        move_url = f"{LICHESS_API_BASE}/bot/game/{game_id}/move/{best_move}"
                        lichess_request(move_url, token, data={}, method="POST")

    except Exception as e:
        print(f"[ERROR] Game loop exception: {e}")
    finally:
        engine.close()
        print(f"[GAME] Finished game {game_id}.")


def event_stream_loop(token, bot_id, engine_path, depth):
    url = f"{LICHESS_API_BASE}/stream/event"
    print("[BOT] Subscribing to Lichess event stream...")
    req = urllib.request.Request(url, headers={"Authorization": f"Bearer {token}"})

    while True:
        try:
            response = urllib.request.urlopen(req)
            for raw_line in response:
                line = raw_line.decode("utf-8").strip()
                if not line:
                    continue

                event = json.loads(line)
                event_type = event.get("type")

                if event_type == "challenge":
                    challenge = event["challenge"]
                    ch_id = challenge["id"]
                    challenger = challenge["challenger"]["name"]
                    variant = challenge["variant"]["key"]
                    print(f"[EVENT] Incoming {variant} challenge from {challenger} (ID: {ch_id})")

                    if variant == "standard":
                        accept_challenge(ch_id, token)
                    else:
                        print(f"[EVENT] Declining non-standard variant: {variant}")

                elif event_type == "gameStart":
                    game_id = event["game"]["gameId"]
                    t = threading.Thread(
                        target=handle_game,
                        args=(game_id, bot_id, engine_path, token, depth),
                        daemon=True
                    )
                    t.start()

        except urllib.error.HTTPError as e:
            print(f"[ERROR] HTTP Error on event stream: {e}")
            time.sleep(5)
        except Exception as e:
            print(f"[ERROR] Event stream error: {e}")
            time.sleep(5)


def main():
    parser = argparse.ArgumentParser(description="Lichess Bot Bridge for my_chess_engine")
    parser.add_argument("--token", type=str, help="Lichess Personal Access Token (or set LICHESS_BOT_TOKEN env var)")
    parser.add_argument("--engine", type=str, default="./target/x86_64-pc-windows-gnu/release/my_chess_engine.exe", help="Path to engine executable")
    parser.add_argument("--depth", type=int, default=6, help="Search depth per move")
    args = parser.parse_args()

    token = args.token or os.environ.get("LICHESS_BOT_TOKEN")
    if not token:
        print("=" * 60)
        print("LICHESS BOT SETUP REQUIRED")
        print("=" * 60)
        print("Please provide a Lichess Personal Access Token with 'bot:play' scope.")
        print("Options:")
        print("  1. Set environment variable:  $env:LICHESS_BOT_TOKEN='your_token_here'")
        print("  2. Pass as argument:          python lichess_bot.py --token your_token_here")
        print("=" * 60)
        sys.exit(1)

    if not os.path.exists(args.engine):
        # Fallback check standard release path
        fallback = "./target/release/my_chess_engine.exe"
        if os.path.exists(fallback):
            args.engine = fallback
        else:
            print(f"[ERROR] Engine binary not found at '{args.engine}'. Please run `cargo build --release` first.")
            sys.exit(1)

    print(f"[BOT] Initializing bridge with engine: {args.engine}")
    account = get_account_info(token)
    if not account:
        sys.exit(1)

    bot_id = account.get("id")
    username = account.get("username")
    title = account.get("title")

    print(f"[BOT] Logged in as: {username} (ID: {bot_id}, Title: {title or 'User'})")

    if title != "BOT":
        print("[WARNING] Account is not yet upgraded to BOT status.")
        print("To upgrade an existing account to BOT status on Lichess, use:")
        print(f"  curl -X POST https://lichess.org/api/bot/upgrade -H 'Authorization: Bearer {token}'")

    event_stream_loop(token, bot_id, args.engine, args.depth)


if __name__ == "__main__":
    main()
