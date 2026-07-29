#!/usr/bin/env python3
"""
Downloads official Stockfish NNUE network file from official-stockfish/networks
"""

import os
import sys
import urllib.request

GITHUB_RAW_BASE = "https://raw.githubusercontent.com/official-stockfish/networks/master/"
NET_NAME = "nn-0000000000a0.nnue"

def main():
    target_path = os.path.join(os.getcwd(), NET_NAME)
    print(f"[*] Downloading Stockfish NNUE network '{NET_NAME}'...")
    url = GITHUB_RAW_BASE + NET_NAME

    req = urllib.request.Request(url, headers={"User-Agent": "Mozilla/5.0"})
    with urllib.request.urlopen(req) as response, open(target_path, "wb") as out_file:
        data = response.read()
        out_file.write(data)

    file_size_mb = os.path.getsize(target_path) / (1024 * 1024)
    print(f"[SUCCESS] Downloaded '{NET_NAME}' ({file_size_mb:.2f} MB) to {target_path}")

if __name__ == "__main__":
    main()
