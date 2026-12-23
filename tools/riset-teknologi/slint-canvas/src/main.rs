use slint::wgpu_30::wgpu;
use slint::winit_030::{winit, WinitWindowAccessor, EventResult};
use std::{cell::RefCell, rc::Rc, time::Instant};
use parley::*;
use vello::{kurbo::{Affine, Rect, Stroke}, peniko::{Color, Fill}, Scene};
slint::include_modules!();
#[derive(Clone, Copy, PartialEq, Debug, Default)] struct Ink([u8;4]);
struct Doc { text: String, preedit: String, fcx: FontContext, lcx: LayoutContext<Ink> }
struct Gpu { device: wgpu::Device, queue: wgpu::Queue, r: vello::Renderer }
const W: u32 = 700; const H: u32 = 660;
fn draw(d: &mut Doc, g: &mut Gpu) -> slint::Image {
    let t0 = Instant::now();
    let caret = d.text.len();
    let full = format!("{}{}", d.text, d.preedit);
    let mut b = d.lcx.ranged_builder(&mut d.fcx, &full, 1.0, true);
    b.push_default(StyleProperty::FontSize(19.0));
    b.push_default(StyleProperty::Brush(Ink([30,41,59,255])));
    b.push_default(StyleProperty::LineHeight(LineHeight::FontSizeRelative(1.5)));
    b.push(StyleProperty::FontWeight(FontWeight::BOLD), 0..14);
    b.push(StyleProperty::Brush(Ink([67,56,202,255])), 0..14);
    if !d.preedit.is_empty() { b.push(StyleProperty::Underline(true), caret..full.len()); }
    let mut l: Layout<Ink> = b.build(&full);
    l.set_alignment(Alignment::Justify, AlignmentOptions::default());
    l.break_all_lines(Some(W as f32 - 120.0));
    let t1 = Instant::now();
    let mut s = Scene::new();
    s.fill(Fill::NonZero, Affine::IDENTITY, Color::WHITE, None, &Rect::new(0.,0.,W as f64,H as f64));
    let off = Affine::translate((60.,60.));
    let sel = Selection::new(Cursor::from_byte_index(&l, 60, Affinity::Downstream), Cursor::from_byte_index(&l, 190, Affinity::Downstream));
    for (r,_) in sel.geometry(&l) { s.fill(Fill::NonZero, off, Color::from_rgba8(14,165,233,60), None, &Rect::new(r.x0,r.y0,r.x1,r.y1)); }
    let mut nc: Vec<i16>=Vec::new(); for line in l.lines() { for item in line.items() { if let PositionedLayoutItem::GlyphRun(gr) = item {
        let run = gr.run(); nc.clear(); nc.extend(run.normalized_coords().iter().map(|c|c.to_bits())); let c = gr.style().brush.0;
        s.draw_glyphs(run.font()).font_size(run.font_size()).transform(off).normalized_coords(&nc)
         .brush(Color::from_rgba8(c[0],c[1],c[2],c[3])).draw(Fill::NonZero, gr.positioned_glyphs().map(|g| vello::Glyph{id:g.id as _,x:g.x,y:g.y}));
        if gr.style().underline.is_some() { let y=(gr.baseline()+3.0) as f64; s.stroke(&Stroke::new(1.5), off, Color::from_rgba8(220,38,38,255), None, &vello::kurbo::Line::new((gr.offset() as f64,y),((gr.offset()+gr.advance()) as f64,y))); }
    }}}
    let cr = Cursor::from_byte_index(&l, full.len(), Affinity::Downstream).geometry(&l, 2.0);
    s.fill(Fill::NonZero, off, Color::from_rgba8(220,38,38,255), None, &Rect::new(cr.x0,cr.y0,cr.x1,cr.y1));
    let tex = g.device.create_texture(&wgpu::TextureDescriptor{label:None,size:wgpu::Extent3d{width:W,height:H,depth_or_array_layers:1},mip_level_count:1,sample_count:1,dimension:wgpu::TextureDimension::D2,format:wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::STORAGE_BINDING|wgpu::TextureUsages::TEXTURE_BINDING|wgpu::TextureUsages::RENDER_ATTACHMENT, view_formats:&[]});
    g.r.render_to_texture(&g.device,&g.queue,&s,&tex.create_view(&Default::default()),&vello::RenderParams{base_color:Color::WHITE,width:W,height:H,antialiasing_method:vello::AaConfig::Area}).unwrap();
    println!("gambar: baris={} tata-letak={:?} adegan+kirim={:?}", l.len(), t1-t0, t1.elapsed());
    slint::Image::try_from(tex).unwrap()
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    slint::BackendSelector::new().backend_name("winit".into()).require_wgpu_30({ let mut c=slint::wgpu_30::WGPUSettings::default(); c.device_required_limits=wgpu::Limits::default(); slint::wgpu_30::WGPUConfiguration::Automatic(c) }).select()?;
    let app = App::new()?;
    let doc = Rc::new(RefCell::new(Doc{ text: "Judul Dokumen. Paragraf ini diratakan kiri-kanan oleh parley lalu digambar vello ke tekstur wgpu yang sama dengan milik Slint. Teks campuran arah: مرحبا بالعالم lalu kembali ke Latin; ligatur office affine; 日本語のテキスト dan हिन्दी. Kalimat tambahan supaya baris cukup banyak untuk menguji perataan dan pemenggalan baris pada lebar kolom yang tetap. ".into(), preedit:String::new(), fcx:FontContext::new(), lcx:LayoutContext::new()}));
    let gpu: Rc<RefCell<Option<Gpu>>> = Default::default();
    let redraw = { let (doc,gpu,w)=(doc.clone(),gpu.clone(),app.as_weak()); Rc::new(move || { let app=w.unwrap(); let mut d=doc.borrow_mut(); if let Some(g)=gpu.borrow_mut().as_mut(){ let i=draw(&mut d,g); app.set_page(i); app.set_doc_text(d.text.as_str().into()); app.set_status(format!("preedit=[{}]",d.preedit).into()); } }) };
    { let gpu=gpu.clone(); let redraw=redraw.clone(); app.window().set_rendering_notifier(move |st,api| { if let (slint::RenderingState::RenderingSetup, slint::GraphicsAPI::WGPU30{device,queue,..})=(st,api) {
        println!("RenderingSetup: wgpu 30 dari Slint diterima");
        let r=vello::Renderer::new(device,vello::RendererOptions::default()).unwrap();
        *gpu.borrow_mut()=Some(Gpu{device:device.clone(),queue:queue.clone(),r}); let rd=redraw.clone(); slint::Timer::single_shot(std::time::Duration::from_millis(1),move||rd()); } })?; }
    { let (doc,redraw)=(doc.clone(),redraw.clone()); app.on_key(move |t| { println!("KEY FocusScope: {:?}",t); if t.chars().all(|c| !c.is_control() && (c as u32) < 0xE000) { doc.borrow_mut().text.push_str(&t); redraw(); } }); }
    { let (doc,redraw)=(doc.clone(),redraw.clone()); app.window().on_winit_window_event(move |w,e| { use winit::event::{WindowEvent,Ime}; if let WindowEvent::Ime(i)=e { println!("IME lewat hook winit: {:?}",i);
        match i { Ime::Preedit(p,_)=>doc.borrow_mut().preedit=p.clone(), Ime::Commit(c)=>{let mut d=doc.borrow_mut(); d.preedit.clear(); d.text.push_str(c)}, _=>{} } 
        let rd=redraw.clone(); slint::Timer::single_shot(std::time::Duration::ZERO,move||rd()); let _=w; return EventResult::PreventDefault; } EventResult::Propagate }); }
    { let w=app.as_weak(); slint::Timer::single_shot(std::time::Duration::from_millis(1500),move|| { let ok=w.unwrap().window().with_winit_window(|w|{ w.set_ime_allowed(true); w.set_ime_cursor_area(winit::dpi::LogicalPosition::new(300,400),winit::dpi::LogicalSize::new(2,24)); }); println!("set_ime_allowed(true) manual: {:?}",ok); }); }
    { let w=app.as_weak(); let ms: u64 = std::env::var("KELUAR_MS").ok().and_then(|v|v.parse().ok()).unwrap_or(20000); slint::Timer::single_shot(std::time::Duration::from_millis(ms),move|| { let _=w; slint::quit_event_loop().unwrap(); }); }
    app.run()?; Ok(())
}
