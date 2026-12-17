"""Says which files, among the folders given, contain the journeys' test token. It prints names,
never the token, and exits 1 when there is one.

    python3 journeys/scan_token.py ~/Developer/Labs/volee/.lead/nomux-2026-12-17
"""
import sys

import journey as J

if __name__ == "__main__":
    found = J.token_in(sys.argv[1:], J.load_token())
    for path in found:
        print("TOKEN FOUND IN " + path)
    print("scan-token: {} file(s) with the token".format(len(found)))
    sys.exit(1 if found else 0)
