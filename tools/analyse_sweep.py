"""Analyse a history sweep (headless-runner sweep) with DuckDB.

Reads out/sweep_years.csv and out/sweep_seeds.csv and writes
out/sweep_report.html: galaxy trade, worlds in shortage and population by
year across seeds (median line, 10th-90th percentile band), the spread of
each seed's lowest 30-day trade, and the seeds that broke a criterion.

Dev-only (needs `pip install duckdb`); never shipped.
Usage, from the project root:  python tools/analyse_sweep.py [out_dir]
"""

import html
import sys
from pathlib import Path

import duckdb

FLOOR_PCT = 30
W, H = 560, 220
PAD = {"l": 64, "r": 16, "t": 12, "b": 32}


def query(out: Path) -> dict:
    con = duckdb.connect()
    years = (out / "sweep_years.csv").as_posix()
    seeds = (out / "sweep_seeds.csv").as_posix()

    def by_year(column: str, scale: float = 1.0):
        return con.execute(
            f"""
            SELECT year,
                   quantile_cont({column}, 0.1) / {scale},
                   quantile_cont({column}, 0.5) / {scale},
                   quantile_cont({column}, 0.9) / {scale}
            FROM read_csv_auto('{years}') GROUP BY year ORDER BY year
            """
        ).fetchall()

    return {
        "trade": by_year("trade_per_day"),
        "short": by_year("shortage_worlds"),
        "people": by_year("people", 1e6),
        "lowest": con.execute(
            f"""
            SELECT floor(lowest_trade_pct / 10) * 10 AS bucket, count(*)
            FROM read_csv_auto('{seeds}') GROUP BY bucket ORDER BY bucket
            """
        ).fetchall(),
        "summary": con.execute(
            f"""
            SELECT count(*), sum(CASE WHEN pass THEN 1 ELSE 0 END),
                   min(lowest_trade_pct), median(lowest_trade_pct),
                   max((SELECT max(year) FROM read_csv_auto('{years}')))
            FROM read_csv_auto('{seeds}')
            """
        ).fetchone(),
        "failing": con.execute(
            f"""
            SELECT seed, lowest_trade_pct, failures
            FROM read_csv_auto('{seeds}') WHERE NOT pass ORDER BY seed
            """
        ).fetchall(),
    }


def nice_max(v: float) -> float:
    if v <= 0:
        return 1.0
    step = 10 ** (len(str(int(v))) - 1)
    return (int(v / step) + 1) * step


def band_chart(cid: str, title: str, unit: str, rows) -> str:
    """Median line over a 10th-90th percentile band, with a hover crosshair."""
    xs = [r[0] for r in rows]
    top = nice_max(max(r[3] for r in rows))
    x0, x1 = min(xs), max(xs)

    def sx(x):
        span = (x1 - x0) or 1
        return PAD["l"] + (x - x0) / span * (W - PAD["l"] - PAD["r"])

    def sy(y):
        return PAD["t"] + (1 - y / top) * (H - PAD["t"] - PAD["b"])

    band = " ".join(f"{sx(r[0]):.1f},{sy(r[3]):.1f}" for r in rows)
    band += " " + " ".join(f"{sx(r[0]):.1f},{sy(r[1]):.1f}" for r in reversed(rows))
    line = " ".join(f"{sx(r[0]):.1f},{sy(r[2]):.1f}" for r in rows)
    grid = "".join(
        f'<line class="grid" x1="{PAD["l"]}" x2="{W - PAD["r"]}" y1="{sy(top * f):.1f}" y2="{sy(top * f):.1f}"/>'
        f'<text class="tick" x="{PAD["l"] - 6}" y="{sy(top * f) + 4:.1f}" text-anchor="end">{fmt(top * f)}</text>'
        for f in (0, 0.5, 1)
    )
    xticks = "".join(
        f'<text class="tick" x="{sx(x):.1f}" y="{H - 10}" text-anchor="{anchor}">year {x}</text>'
        for x, anchor in ((x0, "start"), ((x0 + x1) // 2, "middle"), (x1, "end"))
    )
    data = ";".join(f"{r[0]},{fmt(r[1])},{fmt(r[2])},{fmt(r[3])}" for r in rows)
    table = "".join(
        f"<tr><td>{r[0]}</td><td>{fmt(r[1])}</td><td>{fmt(r[2])}</td><td>{fmt(r[3])}</td></tr>"
        for r in rows
    )
    return f"""
<figure class="card">
  <figcaption><h2>{html.escape(title)}</h2><p>{html.escape(unit)} · median across seeds, band = 10th-90th percentile</p></figcaption>
  <div class="plot" data-chart="{cid}" data-x0="{x0}" data-x1="{x1}" data-rows="{data}">
    <svg viewBox="0 0 {W} {H}" role="img" aria-label="{html.escape(title)} by year">
      {grid}{xticks}
      <polygon class="band" points="{band}"/>
      <polyline class="line" points="{line}"/>
      <line class="cross" x1="0" x2="0" y1="{PAD['t']}" y2="{H - PAD['b']}"/>
    </svg>
    <div class="tip" role="status"></div>
  </div>
  <details><summary>Table</summary><table><thead><tr><th>Year</th><th>10th</th><th>Median</th><th>90th</th></tr></thead><tbody>{table}</tbody></table></details>
</figure>"""


def histogram(rows) -> str:
    """Seeds by their lowest 30-day trade (% of the peak reached so far)."""
    counts = {int(b): c for b, c in rows}
    buckets = list(range(0, 101, 10))
    top = nice_max(max(counts.values(), default=1))
    bw = (W - PAD["l"] - PAD["r"]) / len(buckets)
    bars = ""
    for i, b in enumerate(buckets):
        c = counts.get(b, 0)
        h = c / top * (H - PAD["t"] - PAD["b"])
        x = PAD["l"] + i * bw + 1
        y = H - PAD["b"] - h
        label = f"{b}-{b + 9}%" if b < 100 else "100%"
        bars += (
            f'<rect class="bar" x="{x:.1f}" y="{y:.1f}" width="{bw - 2:.1f}" height="{h:.1f}" rx="2">'
            f"<title>{label}: {c} seeds</title></rect>"
            f'<text class="tick" x="{x + bw / 2 - 1:.1f}" y="{H - 10}" text-anchor="middle">{b}</text>'
        )
    floor_x = PAD["l"] + FLOOR_PCT / 10 * bw
    table = "".join(f"<tr><td>{b}%+</td><td>{counts.get(b, 0)}</td></tr>" for b in buckets)
    return f"""
<figure class="card">
  <figcaption><h2>Lowest 30-day trade per seed</h2><p>% of the highest 30-day trade reached so far · dashed line = {FLOOR_PCT}% floor</p></figcaption>
  <div class="plot">
    <svg viewBox="0 0 {W} {H}" role="img" aria-label="Histogram of each seed's lowest trade">
      <text class="tick" x="{PAD['l'] - 6}" y="{PAD['t'] + 4}" text-anchor="end">{int(top)}</text>
      <line class="grid" x1="{PAD['l']}" x2="{W - PAD['r']}" y1="{H - PAD['b']}" y2="{H - PAD['b']}"/>
      {bars}
      <line class="floor" x1="{floor_x:.1f}" x2="{floor_x:.1f}" y1="{PAD['t']}" y2="{H - PAD['b']}"/>
    </svg>
  </div>
  <details><summary>Table</summary><table><thead><tr><th>Bucket</th><th>Seeds</th></tr></thead><tbody>{table}</tbody></table></details>
</figure>"""


def fmt(v: float) -> str:
    if v == 0:
        return "0"
    return f"{v:,.0f}" if abs(v) >= 100 else f"{v:,.1f}"


STYLE = """
.viz-root { color-scheme: light; --surface-1:#fcfcfb; --surface-2:#f3f2ef; --text-primary:#0b0b0b;
  --text-secondary:#52514e; --grid:#e4e3df; --series-1:#2a78d6; --floor:#52514e; }
@media (prefers-color-scheme: dark) { .viz-root { color-scheme: dark; --surface-1:#1a1a19; --surface-2:#232321;
  --text-primary:#f0efec; --text-secondary:#c3c2b7; --grid:#33332f; --series-1:#3987e5; --floor:#c3c2b7; } }
body { margin:0; font: 14px/1.45 system-ui, sans-serif; }
.viz-root { background: var(--surface-1); color: var(--text-primary); min-height: 100vh; padding: 24px; box-sizing: border-box; }
h1 { font-size: 20px; margin: 0 0 4px; } h2 { font-size: 15px; margin: 0; }
p { margin: 2px 0 0; color: var(--text-secondary); }
.tiles { display: flex; flex-wrap: wrap; gap: 12px; margin: 16px 0; }
.tile { background: var(--surface-2); border-radius: 8px; padding: 10px 14px; min-width: 140px; }
.tile b { display: block; font-size: 22px; } .tile span { color: var(--text-secondary); font-size: 12px; }
.grid-2 { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 560px), 1fr)); gap: 16px; }
.card { margin: 0; background: var(--surface-2); border-radius: 8px; padding: 12px 14px; }
.plot { position: relative; } svg { width: 100%; height: auto; display: block; }
.grid { stroke: var(--grid); stroke-width: 1; } .tick { fill: var(--text-secondary); font-size: 11px; }
.band { fill: var(--series-1); opacity: .18; } .line { fill: none; stroke: var(--series-1); stroke-width: 2; }
.bar { fill: var(--series-1); } .floor { stroke: var(--floor); stroke-dasharray: 4 3; stroke-width: 1.5; }
.cross { stroke: var(--text-secondary); stroke-width: 1; visibility: hidden; }
.tip { position: absolute; top: 4px; pointer-events: none; background: var(--surface-1); color: var(--text-primary);
  border: 1px solid var(--grid); border-radius: 6px; padding: 4px 8px; font-size: 12px; display: none; white-space: nowrap; }
table { border-collapse: collapse; margin-top: 6px; font-size: 12px; } td, th { padding: 2px 10px; text-align: right; }
summary { cursor: pointer; color: var(--text-secondary); margin-top: 6px; }
"""

SCRIPT = """
for (const plot of document.querySelectorAll('[data-chart]')) {
  const rows = plot.dataset.rows.split(';').map(r => r.split(','));
  const svg = plot.querySelector('svg'), cross = plot.querySelector('.cross'), tip = plot.querySelector('.tip');
  const x0 = +plot.dataset.x0, x1 = +plot.dataset.x1, l = %(l)d, r = %(r)d, w = %(w)d;
  svg.addEventListener('pointermove', e => {
    const box = svg.getBoundingClientRect(), vx = (e.clientX - box.left) / box.width * w;
    const year = Math.round(x0 + (vx - l) / (w - l - r) * (x1 - x0));
    const row = rows.find(q => +q[0] === Math.min(x1, Math.max(x0, year)));
    if (!row) return;
    const cx = l + (row[0] - x0) / ((x1 - x0) || 1) * (w - l - r);
    cross.setAttribute('x1', cx); cross.setAttribute('x2', cx); cross.style.visibility = 'visible';
    tip.textContent = `Year ${row[0]}: median ${row[2]} (10th ${row[1]}, 90th ${row[3]})`;
    tip.style.display = 'block'; tip.style.left = Math.min(cx / w * box.width + 8, box.width - tip.offsetWidth) + 'px';
  });
  svg.addEventListener('pointerleave', () => { cross.style.visibility = 'hidden'; tip.style.display = 'none'; });
}
""" % {"l": PAD["l"], "r": PAD["r"], "w": W}


def report(d: dict) -> str:
    total, passed, lowest, median, years = d["summary"]
    tiles = (
        f'<div class="tile"><b>{passed} / {total}</b><span>seeds pass every criterion</span></div>'
        f'<div class="tile"><b>{years}</b><span>years per seed</span></div>'
        f'<div class="tile"><b>{lowest}%</b><span>worst 30-day trade vs peak (floor {FLOOR_PCT}%)</span></div>'
        f'<div class="tile"><b>{median:.0f}%</b><span>median seed\'s worst 30-day trade</span></div>'
    )
    failing = "".join(
        f"<tr><td>{s}</td><td>{p}%</td><td style='text-align:left'>{html.escape(str(f))}</td></tr>"
        for s, p, f in d["failing"]
    ) or "<tr><td colspan='3' style='text-align:left'>None</td></tr>"
    charts = (
        band_chart("trade", "Galaxy trade", "units sold per day, yearly average", d["trade"])
        + band_chart("short", "Worlds in shortage", "worlds short of a need at year end", d["short"])
        + band_chart("people", "Galaxy population", "millions of people", d["people"])
        + histogram(d["lowest"])
    )
    return f"""<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>Frontiers economy sweep</title><style>{STYLE}</style></head>
<body><div class="viz-root"><h1>Economy sweep</h1>
<p>Stage 6 criteria (DESIGN.md §4): no collapse, trade never below {FLOOR_PCT}% of its peak so far, shortages keep starting.</p>
<div class="tiles">{tiles}</div><div class="grid-2">{charts}</div>
<h2 style="margin-top:16px">Seeds that broke a criterion</h2>
<table><thead><tr><th>Seed</th><th>Lowest trade</th><th style="text-align:left">Why</th></tr></thead><tbody>{failing}</tbody></table>
</div><script>{SCRIPT}</script></body></html>"""


def main() -> None:
    out = Path(sys.argv[1] if len(sys.argv) > 1 else "out")
    page = out / "sweep_report.html"
    page.write_text(report(query(out)), encoding="utf-8")
    print(f"report   {page}")


if __name__ == "__main__":
    main()
