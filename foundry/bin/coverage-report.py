"""Summarize gcov data from build-cov/ into per-module and per-function TSVs.

Uses `gcov --json-format --stdout` (gcc >= 9). Run via `foundry/bin/coverage report`.
"""
import gzip, json, os, subprocess, sys
from collections import defaultdict

B = os.path.abspath(sys.argv[1])
OBJ = os.path.join(B, "src/nvim/CMakeFiles/nvim_bin.dir")
# Write next to this script's checkout (foundry/assess), not the cwd's.
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "assess")
os.makedirs(OUT, exist_ok=True)

mods = {}
funcs = []
for dp, _, fs in os.walk(OBJ):
    for f in fs:
        if not f.endswith(".c.gcno"):
            continue
        rel = os.path.relpath(os.path.join(dp, f), OBJ)[: -len(".c.gcno")]
        if rel.startswith("__/") or "termkey" in rel:
            continue
        gcno = os.path.join(dp, f)
        if not os.path.exists(gcno[:-5] + ".gcda"):
            mods[rel] = (0, None, 0, None)  # never executed
            continue
        r = subprocess.run(["gcov", "--json-format", "--stdout", gcno[:-5] + ".o"],
                           capture_output=True, cwd=dp)
        if r.returncode != 0 or not r.stdout:
            sys.exit(f"gcov failed on {gcno}: {r.stderr.decode(errors='replace')}")
        data = r.stdout
        if data[:2] == b"\x1f\x8b":
            data = gzip.decompress(data)
        lt = lh = ft = fh = 0
        for line in data.decode().splitlines():
            if not line.strip():
                continue
            j = json.loads(line)
            for fi in j.get("files", []):
                if not fi["file"].endswith("src/nvim/" + rel + ".c"):
                    continue
                for ln in fi["lines"]:
                    lt += 1
                    lh += ln["count"] > 0
                for fn in fi["functions"]:
                    ft += 1
                    fh += fn["execution_count"] > 0
                    funcs.append((rel, fn["name"], fn["start_line"], fn["execution_count"],
                                  fn["blocks_executed"], fn["blocks"]))
        mods[rel] = (lt, lh, ft, fh)

with open(os.path.join(OUT, "coverage.tsv"), "w") as o:
    o.write("module\tlines\tline_pct\tfunctions\tfunc_pct\n")
    for m in sorted(mods):
        lt, lh, ft, fh = mods[m]
        lp = f"{100*lh/lt:.1f}" if lt and lh is not None else "0.0"
        fp = f"{100*fh/ft:.1f}" if ft and fh is not None else "0.0"
        o.write(f"{m}\t{lt}\t{lp}\t{ft}\t{fp}\n")

with open(os.path.join(OUT, "coverage-functions.tsv"), "w") as o:
    o.write("module\tfunction\tline\tcalls\tblocks_hit\tblocks\n")
    for row in sorted(funcs):
        o.write("\t".join(map(str, row)) + "\n")
print(f"{len(mods)} modules, {len(funcs)} functions -> {OUT}/coverage*.tsv")
