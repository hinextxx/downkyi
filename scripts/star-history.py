"""Render a private-repo-friendly snapshot. Only dates and counts go into the SVG."""
from collections import Counter
from datetime import datetime, timezone
from pathlib import Path
import subprocess


def render(created, today, timestamps):
    counts = Counter(stamp[:10] for stamp in timestamps)
    start = datetime.fromisoformat(created[:10]).date()
    days = max(1, (today - start).days)
    maximum = max(2, len(timestamps) + len(timestamps) % 2)
    points = ["56,152"]
    total = 0
    for day, count in sorted(counts.items()):
        x = 56 + (datetime.fromisoformat(day).date() - start).days * 778 / days
        points.append(f"{x:.1f},{152 - 92 * total / maximum:.1f}")
        total += count
        points.append(f"{x:.1f},{152 - 92 * total / maximum:.1f}")
    y = 152 - 92 * total / maximum
    points.append(f"834,{y:.1f}")
    return f"""<svg xmlns="http://www.w3.org/2000/svg" width="880" height="198" viewBox="0 0 880 198" role="img" aria-labelledby="chart">
  <title id="chart">GitHub Stars · {start} – {today} · {total}</title>
  <style>
    svg {{font: 14px -apple-system, BlinkMacSystemFont, sans-serif; fill: #596775}}
    .bg {{fill:#f6f8fa}} .grid {{stroke:#d7dfe6}} .ink {{fill:#142437}}
    @media (prefers-color-scheme:dark) {{
      svg {{fill:#aab8c6}} .bg {{fill:#151b23}} .grid {{stroke:#343e4b}} .ink {{fill:#f0f6fc}}
    }}
  </style>
  <rect class="bg" width="880" height="198" rx="14"/>
  <path d="M36 17l3 6 7 1-5 5 1 7-6-3-6 3 1-7-5-5 7-1Z" fill="#e3a008"/>
  <g class="ink" font-size="16" font-weight="600">
    <text x="56" y="33">GitHub Stars</text>
    <text x="834" y="33" text-anchor="end">{total} star{'s' if total != 1 else ''}</text>
  </g>
  <path class="grid" d="M56 60H834 M56 106H834 M56 152H834" stroke-dasharray="4 4"/>
  <g text-anchor="end">
    <text x="45" y="65">{maximum}</text><text x="45" y="111">{maximum//2}</text><text x="45" y="157">0</text>
  </g>
  <polyline points="{' '.join(points)}" stroke="#2198c6" stroke-width="3" fill="none" stroke-linejoin="round"/>
  <circle cx="834" cy="{y:.1f}" r="5" fill="#2198c6"/>
  <text x="56" y="181">{start}</text><text x="834" y="181" text-anchor="end">{today}</text>
</svg>
"""


if __name__ == "__main__":
    repo = "repos/{owner}/{repo}"
    created = subprocess.check_output(["gh", "api", repo, "--jq", ".created_at"], text=True)
    times = subprocess.check_output([
        "gh", "api", repo + "/stargazers?per_page=100", "--paginate",
        "-H", "Accept: application/vnd.github.star+json", "--jq", ".[].starred_at",
    ], text=True).splitlines()
    target = Path(__file__).resolve().parents[1] / "docs/images/star-history.svg"
    target.write_text(render(created, datetime.now(timezone.utc).date(), times), encoding="utf-8")
