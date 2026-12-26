"""Benchmark instrumented release builds on macOS using local generated HLS."""

import argparse
import contextlib
import functools
import hashlib
import http.server
import json
import os
import pathlib
import re
import shutil
import statistics
import subprocess
import tempfile
import threading
import time


class MediaServer(http.server.SimpleHTTPRequestHandler):
    requests = {}

    def log_message(self, *_):
        pass

    def do_GET(self):
        self.requests[self.path] = self.requests.get(self.path, 0) + 1
        if re.fullmatch(r"/job-\d+\.m3u8", self.path):
            self.path = "/master.m3u8"
            time.sleep(0.2)
        elif self.path.endswith(".ts"):
            time.sleep(0.65)
        super().do_GET()


def tool(path, *args, **kwargs):
    return subprocess.run([path, *args], check=True, **kwargs)


def fixture(ffmpeg, folder):
    tool(ffmpeg, "-nostdin", "-v", "error", "-f", "lavfi", "-i",
         "testsrc2=size=320x180:rate=24", "-f", "lavfi", "-i", "anullsrc",
         "-t", "6", "-c:v", "libx264", "-b:v", "700k", "-c:a", "aac",
         "-g", "24", "-hls_time", "1", "-hls_list_size", "0",
         folder / "media.m3u8")
    (folder / "master.m3u8").write_text(
        '#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=800000,RESOLUTION=320x180,'
        'CODECS="avc1.64000c,mp4a.40.2"\nmedia.m3u8\n')


def benchmark(binary, components, scenario, legacy, port, log, ytdlp):
    with tempfile.TemporaryDirectory(prefix="brisa-bench-") as temp:
        root = pathlib.Path(temp)
        home = root / "home"
        active = home / "Library/Application Support/Brisa/components/Active"
        active.mkdir(parents=True)
        for name in ("yt-dlp", "ffmpeg", "ffprobe", "deno"):
            try:
                os.link(components / name, active / name)
            except OSError:
                shutil.copy2(components / name, active / name)
        dest = root / "files"
        dest.mkdir()
        urls = [f"https://youtu.be/brisa-fixture-{i}" for i in range(4)]
        a, b = (urls[:2], urls[2:]) if scenario == "overlap" else (urls[:3], [])
        env = dict(os.environ, HOME=str(home), BRISA_QA_QUEUE="1",
                   BRISA_QA_BATCH_A="\n".join(a), BRISA_QA_BATCH_B="\n".join(b),
                   BRISA_QA_FOLDER=str(dest), BRISA_QA_HTTP_PORT=str(port),
                   BRISA_QA_TIMEOUT_S="240")
        if legacy:
            env["BRISA_QA_LEGACY"] = "1"
        if ytdlp:
            env["BRISA_QA_YTDLP"] = str(ytdlp.resolve())
        cpu, rss = [], []
        with log.open("w") as output, subprocess.Popen(
            [binary], env=env, stderr=output, stdout=output
        ) as process:
            deadline = time.monotonic() + 265
            while process.poll() is None and time.monotonic() < deadline:
                row = subprocess.run(["ps", "-o", "%cpu=,rss=", "-p", str(process.pid)],
                                     capture_output=True, text=True).stdout.split()
                if len(row) == 2:
                    cpu.append(float(row[0]))
                    rss.append(int(row[1]) / 1024)
                time.sleep(0.2)
            if process.poll() is None:
                process.terminate()
            process.wait(timeout=5)
        text = log.read_text()
        summary = next((line for line in text.splitlines() if line.startswith("QA summary ")), "")
        paths = sorted(dest.glob("*.mp4"))
        if process.returncode != 0 or len(paths) != len(a) + len(b) or "all_done=Some" not in summary:
            raise RuntimeError(
                f"{binary} {scenario}: incomplete ({len(paths)} files, "
                f"{MediaServer.requests}); see {log}")
        files = {}
        for path in paths:
            probe = tool(components / "ffprobe", "-v", "error", "-show_entries",
                         "stream=codec_type,codec_name:format=duration",
                         "-of", "json", path, capture_output=True, text=True)
            meta = json.loads(probe.stdout)
            assert {s["codec_name"] for s in meta["streams"]} == {"aac", "h264"}
            assert 5.9 <= float(meta["format"]["duration"]) <= 6.2
            tool(components / "ffmpeg", "-nostdin", "-v", "error", "-xerror",
                 "-i", path, "-f", "null", "-")
            files[path.name] = dict(bytes=path.stat().st_size,
                                    sha256=hashlib.sha256(path.read_bytes()).hexdigest())
        assert len(list(dest.iterdir())) == len(paths), "staging artifacts left behind"
        return dict(summary=summary, files=files, app_mean_cpu=statistics.mean(cpu),
                    app_peak_rss_mib=max(rss), requests=dict(MediaServer.requests))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--before", required=True, type=pathlib.Path)
    parser.add_argument("--after", required=True, type=pathlib.Path)
    parser.add_argument("--components", required=True, type=pathlib.Path)
    parser.add_argument("--output", required=True, type=pathlib.Path)
    parser.add_argument("--trials", type=int, default=3)
    parser.add_argument("--yt-dlp", type=pathlib.Path,
                        help="optional same-version Python yt-dlp for both builds")
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as directory:
        fixture(args.components / "ffmpeg", pathlib.Path(directory))
        handler = functools.partial(MediaServer, directory=directory)
        with http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler) as server:
            threading.Thread(target=server.serve_forever, daemon=True).start()
            with contextlib.ExitStack() as stack:
                stack.callback(server.shutdown)
                versions = [("before", args.before), ("after", args.after)]
                for trial in range(args.trials):
                    for scenario in ("batch", "overlap"):
                        for version, binary in versions[::1 if trial % 2 == 0 else -1]:
                            MediaServer.requests = {}
                            stem = args.output / f"{trial}-{scenario}-{version}"
                            result = benchmark(binary.resolve(), args.components, scenario,
                                               version == "before", server.server_port,
                                               stem.with_suffix(".log"), args.yt_dlp)
                            stem.with_suffix(".json").write_text(json.dumps(result, indent=2))
                            print(trial, scenario, version, result["summary"], flush=True)


if __name__ == "__main__":
    main()
