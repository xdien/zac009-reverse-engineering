#!/usr/bin/env python3
"""Plot limiter transfer curve and estimate threshold from measured levels.

Offline only. Accepts a CSV with columns:
  input_dbfs, output_dbfs_limiter_disabled, output_dbfs_limiter_enabled
(or input_dbfs, output_disabled_dbfs, output_enabled_dbfs). All levels in dBFS.
Outputs a dependency-free SVG plot and a JSON summary. Missing/blank measurements
are rejected with a clear error so the operator knows the worksheet is unfilled.
"""
from __future__ import annotations

import argparse
import csv
import json
import math
from pathlib import Path

REQUIRED_INPUT = ('input_dbfs',)
COLUMN_ALIASES = {
    'input_dbfs': ('input_dbfs', 'input_db', 'input'),
    'output_disabled_dbfs': ('output_dbfs_limiter_disabled', 'output_disabled_dbfs',
                             'output_disabled', 'disabled_output_dbfs'),
    'output_enabled_dbfs': ('output_dbfs_limiter_enabled', 'output_enabled_dbfs',
                            'output_enabled', 'enabled_output_dbfs'),
}


def _pick_columns(fieldnames: list[str]) -> dict[str, str]:
    lower = {str(name).strip(): name for name in fieldnames or []}
    found = {}
    for key, aliases in COLUMN_ALIASES.items():
        for alias in aliases:
            if alias in lower:
                found[key] = lower[alias]
                break
    missing = [k for k in ('input_dbfs', 'output_disabled_dbfs', 'output_enabled_dbfs') if k not in found]
    if missing:
        raise ValueError(f'missing required CSV column(s): {", ".join(missing)}; '
                         f'found: {sorted(lower)}')
    return found


def _number(row: dict, column: str, row_number: int) -> float:
    raw = (row.get(column) or '').strip()
    if not raw:
        raise ValueError(f'row {row_number}: {column} is blank — fill measurements before plotting')
    try:
        return float(raw)
    except ValueError as exc:
        raise ValueError(f'row {row_number}: {column}={raw!r} is not numeric') from exc


def load_measurements(path: Path) -> list[dict]:
    with Path(path).open(newline='', encoding='utf-8') as handle:
        reader = csv.DictReader(handle)
        columns = _pick_columns(list(reader.fieldnames or []))
        rows = []
        for number, row in enumerate(reader, start=2):
            if not any((value or '').strip() for value in row.values()):
                continue
            rows.append({
                'row': number,
                'input_dbfs': _number(row, columns['input_dbfs'], number),
                'output_disabled_dbfs': _number(row, columns['output_disabled_dbfs'], number),
                'output_enabled_dbfs': _number(row, columns['output_enabled_dbfs'], number),
            })
    if len(rows) < 2:
        raise ValueError('need at least two measurement rows to estimate a threshold')
    rows.sort(key=lambda item: item['input_dbfs'])
    return rows


def estimate_threshold(rows: list[dict], divergence_db: float = 0.5) -> dict:
    """First input level where enabled output is at least divergence_db below disabled.

    The measurement is discrete; report the first observed point and a bounded
    midpoint interpolation against the previous point when available.
    """
    first = None
    prev = None
    for row in rows:
        gap = row['output_disabled_dbfs'] - row['output_enabled_dbfs']
        row['gain_reduction_db'] = round(gap, 3)
    for row in rows:
        gap = row['output_disabled_dbfs'] - row['output_enabled_dbfs']
        if gap >= divergence_db:
            first = row
            break
        prev = row
    if first is None:
        return {'threshold_input_dbfs': None,
                'threshold_status': 'NOT_DETECTED_AT_MEASURED_LEVELS',
                'divergence_db': divergence_db,
                'max_gain_reduction_db': round(max(
                    (r['output_disabled_dbfs'] - r['output_enabled_dbfs'] for r in rows),
                    default=0.0), 3)}
    estimate = first['input_dbfs']
    if prev is not None:
        gap_prev = prev['output_disabled_dbfs'] - prev['output_enabled_dbfs']
        if first['input_dbfs'] != prev['input_dbfs']:
            frac = (divergence_db - gap_prev) / max(1e-12, (first['output_disabled_dbfs']
                    - first['output_enabled_dbfs'] - gap_prev))
            frac = min(1.0, max(0.0, frac))
            estimate = prev['input_dbfs'] + frac * (first['input_dbfs'] - prev['input_dbfs'])
    slope_enabled = None
    if len(rows) >= 2:
        above = [r for r in rows if r['input_dbfs'] >= first['input_dbfs']]
        if len(above) >= 2 and above[-1]['input_dbfs'] != above[0]['input_dbfs']:
            slope_enabled = (above[-1]['output_enabled_dbfs'] - above[0]['output_enabled_dbfs']) / (
                above[-1]['input_dbfs'] - above[0]['input_dbfs'])
    return {
        'threshold_input_dbfs': round(estimate, 3),
        'threshold_status': 'ESTIMATED',
        'threshold_first_observed_input_dbfs': first['input_dbfs'],
        'divergence_db': divergence_db,
        'enabled_slope_above_threshold': None if slope_enabled is None else round(slope_enabled, 3),
        'max_gain_reduction_db': round(max(
            r['output_disabled_dbfs'] - r['output_enabled_dbfs'] for r in rows), 3),
    }


def _svg_path(points: list[tuple[float, float]], x0: float, y0: float, w: float, h: float,
              xmin: float, xmax: float, ymin: float, ymax: float) -> str:
    coords = []
    for x, y in points:
        px = x0 + (x - xmin) / max(1e-9, (xmax - xmin)) * w
        py = y0 + h - (y - ymin) / max(1e-9, (ymax - ymin)) * h
        coords.append(f'{px:.1f},{py:.1f}')
    return ' '.join(coords)


def render_svg(rows: list[dict], summary: dict) -> str:
    width, height = 900, 560
    left, top, plot_w, plot_h = 80, 50, 740, 420
    all_x = [r['input_dbfs'] for r in rows]
    all_y = [r['output_disabled_dbfs'] for r in rows] + [r['output_enabled_dbfs'] for r in rows]
    xmin, xmax = min(all_x) - 2, max(all_x) + 2
    ymin, ymax = min(all_y) - 2, max(all_y) + 2
    disabled = [(r['input_dbfs'], r['output_disabled_dbfs']) for r in rows]
    enabled = [(r['input_dbfs'], r['output_enabled_dbfs']) for r in rows]
    parts = [
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}">',
        '<rect width="100%" height="100%" fill="#ffffff"/>',
        f'<rect x="{left}" y="{top}" width="{plot_w}" height="{plot_h}" fill="#fafafa" stroke="#333"/>',
        f'<text x="{left + plot_w / 2}" y="24" text-anchor="middle" font-family="sans-serif" font-size="18">Limiter transfer curve</text>',
    ]
    # grid/ticks
    for i in range(6):
        x = xmin + (xmax - xmin) * i / 5
        px = left + plot_w * i / 5
        parts.append(f'<line x1="{px:.1f}" y1="{top}" x2="{px:.1f}" y2="{top + plot_h}" stroke="#ddd"/>')
        parts.append(f'<text x="{px:.1f}" y="{top + plot_h + 20}" text-anchor="middle" font-family="sans-serif" font-size="11">{x:.1f}</text>')
        y = ymin + (ymax - ymin) * i / 5
        py = top + plot_h - plot_h * i / 5
        parts.append(f'<line x1="{left}" y1="{py:.1f}" x2="{left + plot_w}" y2="{py:.1f}" stroke="#ddd"/>')
        parts.append(f'<text x="{left - 8}" y="{py + 4:.1f}" text-anchor="end" font-family="sans-serif" font-size="11">{y:.1f}</text>')
    parts.append(f'<polyline points="{_svg_path(disabled, left, top, plot_w, plot_h, xmin, xmax, ymin, ymax)}" fill="none" stroke="#777" stroke-width="2" stroke-dasharray="6 4"/>')
    parts.append(f'<polyline points="{_svg_path(enabled, left, top, plot_w, plot_h, xmin, xmax, ymin, ymax)}" fill="none" stroke="#1565c0" stroke-width="3"/>')
    for x, y in enabled:
        px = left + (x - xmin) / (xmax - xmin) * plot_w
        py = top + plot_h - (y - ymin) / (ymax - ymin) * plot_h
        parts.append(f'<circle cx="{px:.1f}" cy="{py:.1f}" r="4" fill="#1565c0"/>')
    threshold = summary.get('threshold_input_dbfs')
    if threshold is not None:
        px = left + (threshold - xmin) / (xmax - xmin) * plot_w
        parts.append(f'<line x1="{px:.1f}" y1="{top}" x2="{px:.1f}" y2="{top + plot_h}" stroke="#d32f2f" stroke-width="2"/>')
        parts.append(f'<text x="{px + 6:.1f}" y="{top + 18}" fill="#d32f2f" font-family="sans-serif" font-size="13">threshold ≈ {threshold:.2f} dBFS</text>')
    parts.extend([
        f'<text x="{left + plot_w / 2}" y="{height - 18}" text-anchor="middle" font-family="sans-serif" font-size="14">Input level (dBFS)</text>',
        f'<text x="18" y="{top + plot_h / 2}" text-anchor="middle" font-family="sans-serif" font-size="14" transform="rotate(-90 18 {top + plot_h / 2})">Output level (dBFS)</text>',
        f'<line x1="{left}" y1="{height - 60}" x2="{left + 26}" y2="{height - 60}" stroke="#777" stroke-dasharray="6 4" stroke-width="2"/>',
        f'<text x="{left + 34}" y="{height - 56}" font-family="sans-serif" font-size="12">limiter disabled</text>',
        f'<line x1="{left + 170}" y1="{height - 60}" x2="{left + 196}" y2="{height - 60}" stroke="#1565c0" stroke-width="3"/>',
        f'<text x="{left + 204}" y="{height - 56}" font-family="sans-serif" font-size="12">limiter enabled</text>',
        '</svg>',
    ])
    return '\n'.join(parts) + '\n'


def plot_and_estimate(csv_path: Path, svg_path: Path | None = None,
                      json_path: Path | None = None, divergence_db: float = 0.5) -> dict:
    rows = load_measurements(csv_path)
    summary = estimate_threshold(rows, divergence_db=divergence_db)
    summary['rows'] = rows
    summary['source_csv'] = str(csv_path)
    svg_path = Path(svg_path) if svg_path else Path(csv_path).with_suffix('.svg')
    json_path = Path(json_path) if json_path else Path(csv_path).with_suffix('.json')
    svg_path.write_text(render_svg(rows, summary), encoding='utf-8')
    summary['svg'] = str(svg_path)
    summary['json'] = str(json_path)
    json_path.write_text(json.dumps(summary, indent=2, sort_keys=True) + '\n', encoding='utf-8')
    return summary


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--csv', type=Path, required=True)
    parser.add_argument('--svg', type=Path, default=None)
    parser.add_argument('--json', type=Path, default=None)
    parser.add_argument('--divergence-db', type=float, default=0.5)
    args = parser.parse_args(argv)
    try:
        summary = plot_and_estimate(args.csv, args.svg, args.json, args.divergence_db)
    except ValueError as exc:
        parser.error(str(exc))
    print(json.dumps({k: v for k, v in summary.items() if k != 'rows'}, indent=2, sort_keys=True))
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
