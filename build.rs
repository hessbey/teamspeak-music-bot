//! Embeds the web dashboard (Next.js static export from dashboard/out) into the binary.
//! If the dashboard has not been built (`npm run build` in dashboard/), an explanatory page
//! is embedded instead.

use std::path::{Path, PathBuf};

fn collect(dir: &Path, root: &Path, out: &mut Vec<(String, PathBuf)>) {
	let Ok(entries) = std::fs::read_dir(dir) else { return };
	for e in entries.flatten() {
		let p = e.path();
		if p.is_dir() {
			collect(&p, root, out);
		} else {
			let rel = p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
			out.push((rel, p.canonicalize().unwrap()));
		}
	}
}

fn content_type(path: &str) -> &'static str {
	match path.rsplit('.').next().unwrap_or("") {
		"html" => "text/html; charset=utf-8",
		"js" => "application/javascript; charset=utf-8",
		"css" => "text/css; charset=utf-8",
		"json" => "application/json",
		"woff2" => "font/woff2",
		"svg" => "image/svg+xml",
		"png" => "image/png",
		"ico" => "image/x-icon",
		"txt" => "text/plain; charset=utf-8",
		_ => "application/octet-stream",
	}
}

fn main() {
	let root = Path::new("dashboard/out");
	println!("cargo:rerun-if-changed=dashboard/out");
	let mut files = Vec::new();
	collect(root, root, &mut files);
	files.retain(|(rel, _)| (!rel.ends_with(".map") && !rel.ends_with(".txt")) || rel.contains("OFL"));
	files.sort();
	let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
	let mut code =
		String::from("/// Dashboard files: (path, content type, contents).\npub static FILES: &[(&str, &str, &[u8])] = &[\n");
	if files.iter().any(|(rel, _)| rel == "index.html") {
		for (rel, abs) in &files {
			code.push_str(&format!("\t({:?}, {:?}, include_bytes!({:?})),\n", rel, content_type(rel), abs));
		}
	} else {
		println!("cargo:warning=Dashboard not built: run `npm ci && npm run build` in dashboard/");
		let page = out_dir.join("dashboard-missing.html");
		std::fs::write(
			&page,
			"<!doctype html><html lang=\"en\"><meta charset=\"utf-8\"><title>WEJDENE</title>\
			 <body><h1>Dashboard not built</h1><p>Run <code>npm ci &amp;&amp; npm run build</code> \
			 in the <code>dashboard/</code> folder, then rebuild the bot (or use the Docker image).</p>\
			 <p lang=\"fr\">Tableau de bord non construit : lance <code>npm ci &amp;&amp; npm run build</code> \
			 dans le dossier <code>dashboard/</code>, puis recompile le bot (ou utilise l'image Docker).</p></body></html>",
		)
		.unwrap();
		code.push_str(&format!("\t(\"index.html\", \"text/html; charset=utf-8\", include_bytes!({:?})),\n", page));
	}
	code.push_str("];\n");
	std::fs::write(out_dir.join("dashboard.rs"), code).unwrap();
}
