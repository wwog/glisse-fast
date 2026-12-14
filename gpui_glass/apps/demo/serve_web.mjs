// Small static server for the web demo with Brotli/gzip precompression.
// The GPUI WASM is ~8 MB raw, ~2.4 MB Brotli, so this matters on mobile.
import http from "node:http";
import fs from "node:fs";
import path from "node:path";
import zlib from "node:zlib";

const root = path.resolve(process.env.ROOT || "dist-web");
const port = Number(process.env.PORT || 8080);
const host = process.env.HOST || "0.0.0.0";
const cache = new Map();

const types = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".mjs": "text/javascript; charset=utf-8",
  ".wasm": "application/wasm",
  ".css": "text/css; charset=utf-8",
  ".json": "application/json",
  ".png": "image/png",
  ".jpg": "image/jpeg",
  ".svg": "image/svg+xml",
  ".ico": "image/x-icon",
};

function encoded(file, encoding) {
  const stat = fs.statSync(file);
  const key = `${file}:${stat.mtimeMs}:${encoding}`;
  if (cache.has(key)) return cache.get(key);
  const raw = fs.readFileSync(file);
  const body =
    encoding === "br"
      ? zlib.brotliCompressSync(raw, {
          params: { [zlib.constants.BROTLI_PARAM_QUALITY]: 11 },
        })
      : zlib.gzipSync(raw, { level: 9 });
  const value = { body, cacheKey: key };
  cache.set(key, value);
  if (cache.size > 64) {
    const oldest = cache.keys().next().value;
    cache.delete(oldest);
  }
  return value;
}

const server = http.createServer((req, res) => {
  if (req.method !== "GET" && req.method !== "HEAD") {
    res.writeHead(405, { Allow: "GET, HEAD" });
    res.end();
    return;
  }
  let pathname;
  try {
    pathname = decodeURIComponent(new URL(req.url, "http://localhost").pathname);
  } catch {
    res.writeHead(400);
    res.end("bad request");
    return;
  }
  if (pathname === "/") pathname = "/index.html";
  const file = path.resolve(root, "." + pathname);
  if (!file.startsWith(root + path.sep)) {
    res.writeHead(403);
    res.end("forbidden");
    return;
  }
  let stat;
  try {
    stat = fs.statSync(file);
  } catch {
    res.writeHead(404);
    res.end("not found");
    return;
  }
  if (!stat.isFile()) {
    res.writeHead(404);
    res.end("not found");
    return;
  }

  const ext = path.extname(file).toLowerCase();
  const type = types[ext] || "application/octet-stream";
  const accepts = req.headers["accept-encoding"] || "";
  const compressible = [".html", ".js", ".mjs", ".wasm", ".css", ".json", ".svg"].includes(ext);
  let encoding = null;
  // Cloudflare Quick Tunnel forwards gzip but strips origin Brotli. Prefer
  // gzip so the 8 MB WASM reaches phones as ~3.2 MB; Brotli remains for
  // direct/LAN use when a client asks for it explicitly without gzip.
  if (compressible && /\bgzip\b/.test(accepts)) encoding = "gzip";
  else if (compressible && /\bbr\b/.test(accepts)) encoding = "br";

  const headers = {
    "Content-Type": type,
    "Cache-Control":
      ext === ".html"
        ? "no-cache"
        : ext === ".wasm" || ext === ".js"
          ? "public, max-age=31536000, immutable"
          : "public, max-age=3600",
    Vary: "Accept-Encoding",
    "Access-Control-Allow-Origin": "*",
    "Cross-Origin-Resource-Policy": "cross-origin",
  };

  if (encoding) {
    const { body } = encoded(file, encoding);
    headers["Content-Encoding"] = encoding;
    headers["Content-Length"] = body.length;
    res.writeHead(200, headers);
    if (req.method === "HEAD") res.end();
    else res.end(body);
  } else {
    headers["Content-Length"] = stat.size;
    res.writeHead(200, headers);
    if (req.method === "HEAD") res.end();
    else fs.createReadStream(file).pipe(res);
  }
});

server.listen(port, host, () => {
  console.log(`gpui glass web: http://${host}:${port}  root=${root}`);
});
