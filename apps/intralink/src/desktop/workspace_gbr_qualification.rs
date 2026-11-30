//! Explicit local generated NVENC/CUVID -> safe GBR -> native window proof.
//! No runtime codec, arbitrary input, transport, capture or input injection.
use anyhow::{Context, Result, ensure};
use intralink_core::media::gbr_fixture::{
    Backend, Codec, Format, Matrix, Profile, Range, interleave_generated_gbr24,
};
use serde_json::Value;
use std::{path::Path, process::Stdio, time::Duration};
use tokio::{
    io::AsyncReadExt,
    process::{Child, Command},
    time::{Instant, timeout, timeout_at},
};

const WIDTH: usize = 1920;
const HEIGHT: usize = 1080;
const PIXELS: usize = WIDTH * HEIGHT;
const BYTES: usize = PIXELS * 3;
const FRAMES: usize = 120;
const LIMIT: Duration = Duration::from_secs(90);

fn command(program: &str) -> Command {
    let mut c = Command::new(program);
    c.kill_on_drop(true)
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    c
}

async fn generate(path: &Path) -> Result<()> {
    let mut c = command("ffmpeg");
    c.args([
        "-hide_banner",
        "-v",
        "error",
        "-xerror",
        "-nostdin",
        "-f",
        "lavfi",
        "-i",
        "testsrc=size=1920x1080:rate=60",
        "-frames:v",
        "120",
        "-vf",
        "format=gbrp",
        "-c:v",
        "hevc_nvenc",
        "-preset",
        "p4",
        "-tune",
        "ll",
        "-rc",
        "constqp",
        "-qp",
        "28",
        "-rc-lookahead",
        "0",
        "-g",
        "60",
        "-bf",
        "0",
        "-zerolatency",
        "1",
        "-profile:v",
        "rext",
        "-pix_fmt",
        "gbrp",
        "-colorspace",
        "rgb",
        "-color_range",
        "pc",
        "-color_primaries",
        "bt709",
        "-color_trc",
        "bt709",
        "-f",
        "hevc",
        "-n",
    ])
    .arg(path)
    .stdout(Stdio::null());
    let mut child = c.spawn().context("Start generated NVENC encoder")?;
    let result = timeout(LIMIT, async {
        ensure!(
            child.wait().await?.success(),
            "Explicit generated NVENC failed"
        );
        Ok::<_, anyhow::Error>(())
    })
    .await
    .context("Generated encoder deadline")
    .and_then(|r| r);
    if result.is_err() {
        combine_cleanup(result, stop(&mut child).await)?;
    }
    let len = std::fs::metadata(path)?.len();
    ensure!(
        (1..=64 * 1024 * 1024).contains(&len),
        "Generated bitstream extent"
    );
    Ok(())
}

async fn profile(path: &Path) -> Result<()> {
    let mut c = command("ffprobe");
    c.args([
        "-v",
        "error",
        "-select_streams",
        "v:0",
        "-count_packets",
        "-show_entries",
        "stream=codec_name,profile,width,height,pix_fmt,color_space,color_range,nb_read_packets",
        "-of",
        "json",
    ])
    .arg(path)
    .stdout(Stdio::piped());
    let mut child = c.spawn().context("Start generated profile probe")?;
    let result = timeout(LIMIT, async {
        let stdout = child.stdout.take().context("Probe stdout")?;
        let mut bytes = Vec::new();
        stdout.take(16385).read_to_end(&mut bytes).await?;
        ensure!(bytes.len() <= 16384, "Generated probe output cap");
        ensure!(
            child.wait().await?.success(),
            "Generated profile probe failed"
        );
        let value: Value = serde_json::from_slice(&bytes)?;
        let streams = value["streams"]
            .as_array()
            .context("Profile stream array")?;
        ensure!(streams.len() == 1, "Exactly one generated stream");
        let stream = &streams[0];
        ensure!(
            stream["codec_name"] == "hevc"
                && stream["profile"] == "Rext"
                && stream["width"] == WIDTH as u64
                && stream["height"] == HEIGHT as u64
                && stream["pix_fmt"] == "gbrp"
                && stream["color_space"] == "gbr"
                && stream["color_range"] == "pc"
                && stream["nb_read_packets"]
                    .as_str()
                    .and_then(|count| count.parse::<usize>().ok())
                    == Some(FRAMES),
            "Generated profile mismatch"
        );
        Ok::<_, anyhow::Error>(())
    })
    .await
    .context("Generated profile probe deadline")
    .and_then(|r| r);
    if result.is_err() {
        return combine_cleanup(result, stop(&mut child).await);
    }
    result
}

fn decoder(path: &Path, name: &str, fmt: &str) -> Result<Child> {
    let mut c = command("ffmpeg");
    c.args([
        "-hide_banner",
        "-v",
        "error",
        "-xerror",
        "-nostdin",
        "-noauto_conversion_filters",
        "-c:v",
        name,
        "-f",
        "hevc",
        "-i",
    ])
    .arg(path)
    .args([
        "-map", "0:v:0", "-an", "-sn", "-dn", "-pix_fmt", fmt, "-f", "rawvideo", "pipe:1",
    ])
    .stdout(Stdio::piped());
    c.spawn().context("Start explicit generated decoder")
}

async fn stop(child: &mut Child) -> Result<()> {
    if child.try_wait()?.is_none() {
        child.start_kill()?;
    }
    timeout(Duration::from_secs(5), child.wait())
        .await
        .context("Decoder cleanup deadline")??;
    Ok(())
}

fn combine_cleanup(result: Result<()>, cleanup: Result<()>) -> Result<()> {
    match (result, cleanup) {
        (Ok(()), cleanup) => cleanup,
        (Err(error), Ok(())) => Err(error),
        (Err(error), Err(cleanup)) => {
            Err(error.context(format!("Cleanup also failed: {cleanup:#}")))
        }
    }
}

fn p95(values: &mut [f64]) -> f64 {
    values.sort_by(f64::total_cmp);
    values[(values.len() * 95).div_ceil(100) - 1]
}

#[test]
#[ignore = "explicit local generated NVENC/CUVID qualification with native window"]
fn generated_hevc_gbr_native_presenter_exact_cpu_parity() -> Result<()> {
    super::super::require_graphical_environment()?;
    crate::local::run_async(|| async {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("generated.hevc");
        generate(&path).await?;
        profile(&path).await?;
        let mut window = super::open_window(false, None)?;
        window.set_title("IntraLink | generated HEVC GBR qualification");
        let mut cpu = decoder(&path, "hevc", "gbrp")?;
        let mut gpu = match decoder(&path, "hevc_cuvid", "yuv444p") {
            Ok(child) => child,
            Err(error) => {
                return combine_cleanup(Err(error), stop(&mut cpu).await);
            }
        };
        let start = Instant::now();
        let deadline = start + LIMIT;
        let result=timeout_at(deadline,async{
            let mut reference=cpu.stdout.take().context("CPU planar stdout")?;
            let mut decoded=gpu.stdout.take().context("CUVID planar stdout")?;
            let mut cpu_frame=vec![0;BYTES];
            let mut gpu_frame=vec![0;BYTES];
            let mut rgb=vec![0;BYTES];
            let mut canvas=vec![0u32;PIXELS];
            let mut packs=Vec::with_capacity(FRAMES);
            let mut presents=Vec::with_capacity(FRAMES);
            let mut arrivals=Vec::with_capacity(FRAMES);
            let profile=Profile{backend:Backend::CuvidRaw444,codec:Codec::HevcRext,
                matrix:Matrix::IdentityGbr,range:Range::Full,format:Format::Yuv444p,bits:8};
            for index in 0..FRAMES{
                tokio::try_join!(reference.read_exact(&mut cpu_frame),decoded.read_exact(&mut gpu_frame))?;
                ensure!(cpu_frame==gpu_frame,"Decoded raw plane mismatch at frame {index}");
                let before=Instant::now();
                interleave_generated_gbr24(WIDTH,HEIGHT,profile,&gpu_frame,&mut rgb)
                    .map_err(|e|anyhow::anyhow!("Generated RGB adapter: {e:?}"))?;
                for (i,pixel) in rgb.chunks_exact(3).enumerate(){
                    let expected=[cpu_frame[2*PIXELS+i],cpu_frame[i],cpu_frame[PIXELS+i]];
                    ensure!(pixel==expected,"Packed RGB mismatch at frame {index} pixel {i}");
                    canvas[i]=(u32::from(pixel[0])<<16)|(u32::from(pixel[1])<<8)|u32::from(pixel[2]);
                }
                packs.push(before.elapsed().as_secs_f64()*1000.0);
                let before=Instant::now();
                window.update_with_buffer(&canvas,WIDTH,HEIGHT)
                    .map_err(|e|anyhow::anyhow!("Native generated GBR presentation: {e}"))?;
                ensure!(window.is_open(),"Generated presentation window closed");
                presents.push(before.elapsed().as_secs_f64()*1000.0);
                arrivals.push(start.elapsed().as_secs_f64());
            }
            let mut a=[0u8;1];let mut b=[0u8;1];
            let (x,y)=tokio::try_join!(reference.read(&mut a),decoded.read(&mut b))?;
            ensure!(x==0&&y==0,"Trailing decoded frame data");
            let (cpu_exit,gpu_exit)=tokio::try_join!(cpu.wait(),gpu.wait())?;
            ensure!(cpu_exit.success()&&gpu_exit.success(),"Explicit decoders did not finish successfully");
            let elapsed=start.elapsed().as_secs_f64();
            let mut counts=vec![0;elapsed.floor() as usize];
            for arrival in arrivals {
                if let Some(count)=counts.get_mut(arrival.floor() as usize){*count+=1;}
            }
            println!("NATIVE_GBR_PASS frames={FRAMES} width={WIDTH} height={HEIGHT} packed_exact=true raw_plane_exact=true native_updates={FRAMES} decoded_frame_files=0 wall_ms={:.3} fps={:.3} pack_verify_p95_ms={:.3} present_p95_ms={:.3} complete_seconds={counts:?}",
                elapsed*1000.0,FRAMES as f64/elapsed,p95(&mut packs),p95(&mut presents));
            Ok::<_,anyhow::Error>(())
        }).await.context("Generated decoder/presenter deadline").and_then(|r|r);
        if result.is_err() {
            let (a, b) = tokio::join!(stop(&mut cpu), stop(&mut gpu));
            return combine_cleanup(result, combine_cleanup(a, b));
        }
        result
    })
}
