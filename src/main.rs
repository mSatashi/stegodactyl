//! StegoDactyl — LSB steganography for PNG images and WAV audio.
//!
//! Hide data in the least-significant bits of image pixels or audio samples, and
//! recover it. A tiny web UI is included for interactive demos.

mod stego;

use std::path::PathBuf;

use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    response::{Html, IntoResponse, Response},
    routing::{get, post},
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use clap::{Parser, Subcommand};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Parser)]
#[command(name = "stegodactyl", version, about = "LSB steganography toolkit")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Hide a payload inside an image or audio file
    Embed {
        #[arg(long)]
        image: Option<PathBuf>,
        #[arg(long)]
        audio: Option<PathBuf>,
        #[arg(long)]
        payload: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
    },
    /// Recover a hidden payload
    Extract {
        #[arg(long)]
        image: Option<PathBuf>,
        #[arg(long)]
        audio: Option<PathBuf>,
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    /// Report how many payload bytes a carrier can hide
    Capacity {
        #[arg(long)]
        image: Option<PathBuf>,
        #[arg(long)]
        audio: Option<PathBuf>,
    },
    /// Run the interactive web UI
    Serve {
        #[arg(long, default_value = "0.0.0.0")]
        host: std::net::IpAddr,
        #[arg(long, default_value_t = 8082)]
        port: u16,
    },
}

fn embed(image: Option<&PathBuf>, audio: Option<&PathBuf>, payload: &PathBuf, output: &PathBuf) -> Result<(), Box<dyn std::error::Error>> {
    let data = std::fs::read(payload)?;
    if let Some(img) = image {
        let (w, h, mut px) = stego::png_load(img)?;
        stego::embed_bytes(&mut px, &data)?;
        stego::png_save(output, w, h, &px)?;
    } else if let Some(wavp) = audio {
        let mut wav = stego::Wav::load(wavp)?;
        stego::embed_bytes(wav.samples_mut(), &data)?;
        wav.save(output)?;
    } else {
        eprintln!("provide --image or --audio");
        std::process::exit(1);
    }
    println!("embedded {} bytes -> {}", data.len(), output.display());
    Ok(())
}

fn extract(image: Option<&PathBuf>, audio: Option<&PathBuf>, output: Option<&PathBuf>) -> Result<(), Box<dyn std::error::Error>> {
    let data = if let Some(img) = image {
        let (_, _, px) = stego::png_load(img)?;
        stego::extract_bytes(&px)
    } else if let Some(wavp) = audio {
        let wav = stego::Wav::load(wavp)?;
        stego::extract_bytes(wav.samples())
    } else {
        eprintln!("provide --image or --audio");
        std::process::exit(1);
    };
    match data {
        Some(d) => {
            if let Some(o) = output {
                std::fs::write(o, &d)?;
                println!("wrote {} bytes to {}", d.len(), o.display());
            } else {
                print!("{}", String::from_utf8_lossy(&d));
            }
        }
        None => {
            eprintln!("no steganographic payload found");
            std::process::exit(1);
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Web UI
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
struct EmbedReq {
    image: String,
    payload: String,
}

#[derive(Deserialize)]
struct ExtractReq {
    image: String,
}

fn err(status: StatusCode, msg: &str) -> Response {
    (status, Json(json!({ "error": msg }))).into_response()
}

fn ok(v: Value) -> Response {
    (StatusCode::OK, Json(v)).into_response()
}

async fn api_embed(Json(req): Json<EmbedReq>) -> Response {
    let img_bytes = match STANDARD.decode(&req.image) {
        Ok(b) => b,
        Err(_) => return err(StatusCode::BAD_REQUEST, "invalid base64 image"),
    };
    let (w, h, mut px) = match stego::png_load_bytes(&img_bytes) {
        Ok(x) => x,
        Err(e) => return err(StatusCode::BAD_REQUEST, &e),
    };
    match stego::embed_bytes(&mut px, req.payload.as_bytes()) {
        Ok(()) => match stego::png_save_bytes(w, h, &px) {
            Ok(out) => ok(json!({ "image": STANDARD.encode(out) })),
            Err(e) => err(StatusCode::INTERNAL_SERVER_ERROR, &e),
        },
        Err(e) => err(StatusCode::BAD_REQUEST, &e),
    }
}

async fn api_extract(Json(req): Json<ExtractReq>) -> Response {
    let img_bytes = match STANDARD.decode(&req.image) {
        Ok(b) => b,
        Err(_) => return err(StatusCode::BAD_REQUEST, "invalid base64 image"),
    };
    match stego::png_load_bytes(&img_bytes) {
        Ok((_, _, px)) => match stego::extract_bytes(&px) {
            Some(d) => ok(json!({ "payload": String::from_utf8_lossy(&d) })),
            None => err(StatusCode::BAD_REQUEST, "no payload found"),
        },
        Err(e) => err(StatusCode::BAD_REQUEST, &e),
    }
}

async fn index(State(_): State<()>) -> Html<String> {
    Html(INDEX_HTML.to_string())
}

const INDEX_HTML: &str = r#"<!doctype html><html><head><meta charset="utf-8"><title>StegoDactyl</title>
<style>body{font-family:system-ui;background:#0b0f14;color:#e6e6e6;max-width:640px;margin:2rem auto;padding:0 1rem}
h1{color:#f59e0b}.card{background:#151a21;border-radius:10px;padding:1.4rem;margin:1.5rem 0}
label{display:block;margin:.6rem 0 .2rem;color:#8b98a5;font-size:.85rem}
textarea{width:100%;height:90px;background:#0b0f14;color:#e6e6e6;border:1px solid #2a3340;border-radius:6px;padding:.5rem}
input[type=file]{color:#8b98a5}
button{background:#f59e0b;color:#0b0f14;border:0;padding:.6rem 1.2rem;border-radius:6px;cursor:pointer;font-weight:600;margin-top:.6rem}
pre{background:#0b0f14;padding:1rem;border-radius:6px;white-space:pre-wrap}</style></head><body>
<h1>🦖 StegoDactyl</h1>
<div class="card"><h3>Embed</h3>
<label>PNG image</label><input type="file" id="img" accept="image/png">
<label>Secret payload</label><textarea id="payload" placeholder="type a secret…"></textarea>
<button onclick="embed()">Hide &amp; download</button></div>
<div class="card"><h3>Extract</h3>
<label>Stego PNG image</label><input type="file" id="img2" accept="image/png">
<button onclick="extract()">Reveal payload</button>
<pre id="out"></pre></div>
<script>
function toB64(f){return new Promise((res,rej)=>{const r=new FileReader();r.onload=()=>res(r.result.split(',')[1]);r.onerror=rej;r.readAsDataURL(f);});}
async function embed(){const f=document.getElementById('img').files[0];if(!f)return alert('pick an image');
 const img=await toB64(f);const payload=document.getElementById('payload').value;
 const r=await fetch('/embed',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({image:img,payload})});
 const d=await r.json();if(d.error)return alert(d.error);
 const a=document.createElement('a');a.href='data:image/png;base64,'+d.image;a.download='stego.png';a.click();}
async function extract(){const f=document.getElementById('img2').files[0];if(!f)return alert('pick an image');
 const img=await toB64(f);
 const r=await fetch('/extract',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({image:img})});
 const d=await r.json();document.getElementById('out').textContent=d.payload||d.error||'';}
</script></body></html>"#;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();
    match cli.cmd {
        Cmd::Embed { image, audio, payload, output } => embed(image.as_ref(), audio.as_ref(), &payload, &output)?,
        Cmd::Extract { image, audio, output } => extract(image.as_ref(), audio.as_ref(), output.as_ref())?,
        Cmd::Capacity { image, audio } => {
            let cap = if let Some(img) = image.as_ref() {
                let (_, _, px) = stego::png_load(img)?;
                stego::capacity_bytes(px.len())
            } else if let Some(wavp) = audio.as_ref() {
                let wav = stego::Wav::load(wavp)?;
                stego::capacity_bytes(wav.samples().len())
            } else {
                0
            };
            println!("capacity: {cap} bytes");
        }
        Cmd::Serve { host, port } => {
            let app = Router::new()
                .route("/", get(index))
                .route("/embed", post(api_embed))
                .route("/extract", post(api_extract))
                .with_state(());
            let listener = tokio::net::TcpListener::bind((host, port)).await?;
            println!("🦖 StegoDactyl UI on http://{host}:{port}");
            axum::serve(listener, app).await?;
        }
    }
    Ok(())
}
