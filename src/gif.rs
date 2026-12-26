use super::{Event, Request, command, publish};
use std::{path::Path, process::Command, sync::atomic::Ordering};

impl Request {
    #[cfg(test)]
    pub(super) fn save_gif(&self, bin: &Path, path: &Path) -> Result<Event, String> {
        self.save_gif_reporting(bin, path, |_| {})
    }

    pub(super) fn save_gif_reporting(
        &self,
        bin: &Path,
        path: &Path,
        report: impl Fn(&str),
    ) -> Result<Event, String> {
        let staging =
            tempfile::tempdir_in(path.parent().unwrap()).map_err(|_| "No queda espacio libre.")?;
        let palette = staging.path().join("palette.png");
        let output = staging
            .path()
            .join(path.file_name().unwrap())
            .with_extension("gif");
        let ffmpeg = crate::releases::tool(bin, "ffmpeg")?;
        let input = || {
            let mut cmd = command(&ffmpeg);
            cmd.args(["-nostdin", "-v", "error", "-n", "-i"]).arg(path);
            cmd
        };
        let run = |cmd: &mut Command| -> Result<(), String> {
            if self.cancel.load(Ordering::Acquire) {
                return Err("Cancelado.".into());
            }
            let mut child = cmd.spawn().map_err(|_| "No se pudo iniciar FFmpeg.")?;
            if !self.wait(&mut child)? {
                return Err("No se pudo guardar. Comprueba formato y espacio.".into());
            }
            Ok(())
        };
        run(input()
            .args([
                "-map",
                "0:v:0",
                "-vf",
                "palettegen=stats_mode=diff",
                "-frames:v",
                "1",
                "-update",
                "1",
            ])
            .arg(&palette))?;
        run(input()
            .arg("-i")
            .arg(&palette)
            .args([
                "-filter_complex",
                "[0:v:0][1:v]paletteuse=dither=bayer:bayer_scale=4:diff_mode=rectangle[gif]",
                "-map",
                "[gif]",
                "-an",
                "-fps_mode",
                "passthrough",
                "-enc_time_base",
                "1:100",
                "-loop",
                "0",
                "-map_metadata",
                "-1",
            ])
            .arg(&output))?;
        report("Verificando archivo…");
        let checked = self.probe(bin, &output)?;
        if checked["streams"][0]["codec_name"] != "gif" {
            return Err("Archivo no válido.".into());
        }
        publish(&output, &self.prefs.folder, &self.cancel).map(Event::Saved)
    }
}
