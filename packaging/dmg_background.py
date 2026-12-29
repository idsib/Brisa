from pathlib import Path
import re
import sys

source = Path("icons/wordmark-dark.svg").read_text()
paths = re.findall(r"<path[^>]*/>", source)
out = Path(sys.argv[1])
out.write_text(f'''<svg xmlns="http://www.w3.org/2000/svg" width="680" height="420" viewBox="0 0 680 420">
  <defs>
    <linearGradient id="bg" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0" stop-color="#173f9c"/>
      <stop offset="0.48" stop-color="#2563d8"/>
      <stop offset="1" stop-color="#4c91ef"/>
    </linearGradient>
    <radialGradient id="glow" cx="50%" cy="0%" r="80%">
      <stop offset="0" stop-color="#b9dbff" stop-opacity="0.46"/>
      <stop offset="0.58" stop-color="#6aa6ff" stop-opacity="0.08"/>
      <stop offset="1" stop-color="#0b2b6b" stop-opacity="0.24"/>
    </radialGradient>
    <linearGradient id="shine" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="#ffffff" stop-opacity="0.18"/>
      <stop offset="1" stop-color="#ffffff" stop-opacity="0"/>
    </linearGradient>
  </defs>
  <rect width="680" height="420" fill="url(#bg)"/>
  <rect width="680" height="420" fill="url(#glow)"/>
  <circle cx="70" cy="360" r="210" fill="#0b2b6b" opacity="0.16"/>
  <circle cx="635" cy="35" r="170" fill="#bfe0ff" opacity="0.12"/>
  <rect x="0" y="0" width="680" height="190" fill="url(#shine)"/>
  <g transform="translate(171 42) scale(1.10)" fill="#ffffff" fill-rule="evenodd">
    {''.join(paths)}
  </g>
  <text x="340" y="160" text-anchor="middle" font-family="Inter,-apple-system,Helvetica Neue,Arial,sans-serif" font-size="16" font-weight="500" letter-spacing="0.3" fill="#ffffff" fill-opacity="0.88">Drag Brisa to Applications</text>
  <path d="M302 240h76" stroke="#ffffff" stroke-opacity="0.22" stroke-width="1" stroke-dasharray="2 6"/>
  <path d="M365 234l12 6-12 6" fill="none" stroke="#ffffff" stroke-opacity="0.42" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>
</svg>''')
