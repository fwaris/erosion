//! Render ordinary Plotters drawing areas with Erosion's native canvas.
use erosion_ui::{
    declarative::{canvas, Canvas, ViewNode},
    design::{CanvasFont, CanvasPath, Draw, Point},
};
pub use plotters;
use plotters::{
    coord::Shift,
    drawing::{DrawingArea, DrawingAreaErrorKind, IntoDrawingArea},
};
pub use plotters_backend as backend;
use plotters_backend::{
    BackendColor, BackendCoord, BackendStyle, BackendTextStyle, DrawingBackend, DrawingErrorKind,
    FontTransform,
};

pub type ChartArea<'a> = DrawingArea<CanvasBackend<'a>, Shift>;
pub type ChartError = DrawingAreaErrorKind<std::io::Error>;
type DrawResult = Result<(), DrawingErrorKind<std::io::Error>>;

pub struct ChartDrawing {
    width: u16,
    height: u16,
    pub shapes: Vec<Draw>,
}
impl ChartDrawing {
    pub fn canvas<M>(self, key: &str, label: impl Into<String>) -> ViewNode<M, Canvas> {
        canvas(key, self.width, self.height)
            .label(label)
            .shapes(self.shapes)
    }
}

/// The closure may return application data, such as projected hit targets.
/// Partial output is discarded on error.
pub fn render_chart<T>(
    width: u16,
    height: u16,
    draw: impl FnOnce(&ChartArea<'_>) -> Result<T, ChartError>,
) -> Result<(ChartDrawing, T), ChartError> {
    if width == 0 || height == 0 {
        return Err(ChartError::LayoutError);
    }
    let mut shapes = Vec::new();
    let result = {
        let area =
            CanvasBackend::new((width.into(), height.into()), &mut shapes).into_drawing_area();
        let value = draw(&area)?;
        area.present()?;
        value
    };
    Ok((
        ChartDrawing {
            width,
            height,
            shapes,
        },
        result,
    ))
}

/// Plotters backend that records native canvas operations.
pub struct CanvasBackend<'a> {
    size: (u32, u32),
    shapes: &'a mut Vec<Draw>,
}

impl<'a> CanvasBackend<'a> {
    pub fn new(size: (u32, u32), shapes: &'a mut Vec<Draw>) -> Self {
        Self { size, shapes }
    }
}

fn color(ink: BackendColor) -> String {
    let (r, g, b) = ink.rgb;
    let alpha = (255. * ink.alpha.clamp(0., 1.)).round() as u8;
    if alpha == 255 {
        format!("#{r:02X}{g:02X}{b:02X}")
    } else {
        format!("#{alpha:02X}{r:02X}{g:02X}{b:02X}")
    }
}

impl DrawingBackend for CanvasBackend<'_> {
    type ErrorType = std::io::Error;
    fn get_size(&self) -> (u32, u32) {
        self.size
    }
    fn ensure_prepared(&mut self) -> DrawResult {
        Ok(())
    }
    fn present(&mut self) -> DrawResult {
        Ok(())
    }
    fn draw_text<S: BackendTextStyle>(
        &mut self,
        text: &str,
        style: &S,
        (x, y): BackendCoord,
    ) -> DrawResult {
        use plotters_backend::text_anchor::{HPos, VPos};
        if text.is_empty() || style.color().alpha == 0. {
            return Ok(());
        }
        let anchor = style.anchor();
        self.shapes.push(Draw::Text {
            x: x as f32,
            y: y as f32,
            text: text.into(),
            size: style.size() as f32,
            color: color(style.color()),
            font: Some(CanvasFont {
                family: style.family().as_str().into(),
                style: style.style().as_str().into(),
                anchor_x: match anchor.h_pos {
                    HPos::Left => 0.,
                    HPos::Center => 0.5,
                    HPos::Right => 1.,
                },
                anchor_y: match anchor.v_pos {
                    VPos::Top => 0.,
                    VPos::Center => 0.5,
                    VPos::Bottom => 1.,
                },
                rotation: match style.transform() {
                    FontTransform::None => 0,
                    FontTransform::Rotate90 => 90,
                    FontTransform::Rotate180 => 180,
                    FontTransform::Rotate270 => 270,
                },
            }),
        });
        Ok(())
    }
    fn blit_bitmap(
        &mut self,
        (x, y): BackendCoord,
        (width, height): (u32, u32),
        rgb: &[u8],
    ) -> DrawResult {
        use base64::Engine as _;
        let invalid = |message| {
            DrawingErrorKind::DrawingError(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                message,
            ))
        };
        if width == 0 || height == 0 {
            return Ok(());
        }
        let length = (width as usize)
            .checked_mul(height as usize)
            .and_then(|n| n.checked_mul(3));
        if length != Some(rgb.len()) {
            return Err(invalid("RGB bitmap length does not match dimensions"));
        }
        let mut data = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut data, width, height);
            encoder.set_color(png::ColorType::Rgb);
            encoder.set_depth(png::BitDepth::Eight);
            let encode_error = |e| DrawingErrorKind::DrawingError(std::io::Error::other(e));
            let mut writer = encoder.write_header().map_err(encode_error)?;
            writer.write_image_data(rgb).map_err(encode_error)?;
            writer.finish().map_err(encode_error)?;
        }
        self.shapes.push(Draw::Image {
            x,
            y,
            width,
            height,
            png: base64::engine::general_purpose::STANDARD.encode(data),
        });
        Ok(())
    }
    fn draw_pixel(&mut self, (x, y): BackendCoord, ink: BackendColor) -> DrawResult {
        self.shapes.push(Draw::Rect {
            x: x as f32,
            y: y as f32,
            width: 1.,
            height: 1.,
            color: color(ink),
        });
        Ok(())
    }
    fn draw_line<S: BackendStyle>(
        &mut self,
        a: BackendCoord,
        b: BackendCoord,
        style: &S,
    ) -> DrawResult {
        self.draw_path([a, b], style)
    }
    fn draw_rect<S: BackendStyle>(
        &mut self,
        a: BackendCoord,
        b: BackendCoord,
        style: &S,
        fill: bool,
    ) -> DrawResult {
        if !fill {
            return self.draw_path([a, (b.0, a.1), b, (a.0, b.1), a], style);
        }
        self.shapes.push(Draw::Rect {
            x: a.0.min(b.0) as f32,
            y: a.1.min(b.1) as f32,
            width: a.0.abs_diff(b.0) as f32,
            height: a.1.abs_diff(b.1) as f32,
            color: color(style.color()),
        });
        Ok(())
    }
    fn draw_circle<S: BackendStyle>(
        &mut self,
        (x, y): BackendCoord,
        r: u32,
        style: &S,
        fill: bool,
    ) -> DrawResult {
        let path = CanvasPath::circle(x as f32, y as f32, r as f32);
        let ink = color(style.color());
        self.shapes.push(if fill {
            path.fill(ink)
        } else {
            path.stroke(ink, style.stroke_width() as f32)
        });
        Ok(())
    }
    fn fill_polygon<S: BackendStyle, I: IntoIterator<Item = BackendCoord>>(
        &mut self,
        vertices: I,
        style: &S,
    ) -> DrawResult {
        let mut vertices = vertices.into_iter();
        if let Some((x, y)) = vertices.next() {
            let path = vertices.fold(CanvasPath::new(x as f32, y as f32), |path, (x, y)| {
                path.line_to(x as f32, y as f32)
            });
            self.shapes.push(path.close().fill(color(style.color())));
        }
        Ok(())
    }
    fn draw_path<S: BackendStyle, I: IntoIterator<Item = BackendCoord>>(
        &mut self,
        path: I,
        style: &S,
    ) -> DrawResult {
        let points = path
            .into_iter()
            .map(|(x, y)| Point {
                x: x as f32,
                y: y as f32,
            })
            .collect();
        self.shapes.push(Draw::Stroke {
            points,
            width: style.stroke_width() as f32,
            color: color(style.color()),
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use plotters::{
        prelude::*,
        style::text_anchor::{HPos, Pos, VPos},
    };
    #[test]
    fn native_text_and_translucent_fill_retain_styles() {
        let (drawing, ()) = render_chart(120, 80, |root| {
            root.fill(&RED.mix(0.5))?;
            let font = ("serif", 15, FontStyle::Italic)
                .into_font()
                .transform(FontTransform::Rotate270);
            let style = font.color(&BLUE).pos(Pos::new(HPos::Right, VPos::Center));
            assert!(root.estimate_text_size("axis", &style)?.0 > 0);
            root.draw_text("axis", &style, (15, 50))?;
            Ok(())
        })
        .unwrap();
        assert!(matches!(&drawing.shapes[0],Draw::Rect{color,..} if color=="#80FF0000"));
        assert!(
            matches!(&drawing.shapes[1],Draw::Text{font:Some(font),..} if font.family=="serif" && font.style=="italic" && font.rotation==270 && font.anchor_x==1. && font.anchor_y==0.5)
        );
    }
    #[test]
    fn rgb_blit_is_one_lossless_image_and_invalid_buffers_fail() {
        use base64::Engine;
        let mut shapes = vec![];
        let rgb = [255, 0, 0, 0, 128, 255];
        let mut backend = CanvasBackend::new((10, 10), &mut shapes);
        assert!(backend.blit_bitmap((0, 0), (2, 1), &rgb[..3]).is_err());
        backend.blit_bitmap((3, 4), (2, 1), &rgb).unwrap();
        let [Draw::Image {
            x: 3,
            y: 4,
            width: 2,
            height: 1,
            png,
        }] = shapes.as_slice()
        else {
            panic!("expected one image")
        };
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(png)
            .unwrap();
        let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
            .read_info()
            .unwrap();
        let mut out = [0; 6];
        reader.next_frame(&mut out).unwrap();
        assert_eq!(out, rgb);
    }
    #[test]
    fn drawing_failure_is_returned_to_the_caller() {
        let result = render_chart(320, 180, |area| {
            area.fill(&WHITE)?;
            Err::<(), _>(ChartError::LayoutError)
        });
        assert!(matches!(result, Err(ChartError::LayoutError)));
    }
}
