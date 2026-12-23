use gpui::*; use gpui::prelude::*;
use std::{ops::Range, collections::HashMap, time::Instant};
use parley::{FontContext,LayoutContext,StyleProperty,FontWeight as PW,LineHeight,Alignment,AlignmentOptions,PositionedLayoutItem,Cursor as PCursor,Selection as PSel,Affinity,Layout as PLayout};
#[derive(Clone,Copy,PartialEq,Debug,Default)] struct Ink(u32);
struct Doc{ text:String, marked:Option<Range<usize>>, fh:FocusHandle, fcx:FontContext, lcx:LayoutContext<Ink>, layout:Option<PLayout<Ink>>, fonts:HashMap<(u64,u32),FontId> }
impl Doc{
 fn u8of(&self,u:usize)->usize{ let mut c=0; for (i,ch) in self.text.char_indices(){ if c>=u {return i} c+=ch.len_utf16(); } self.text.len() }
 fn u16of(&self,b:usize)->usize{ self.text[..b].encode_utf16().count() }
 fn relayout(&mut self){ let t=Instant::now(); let mut b=self.lcx.ranged_builder(&mut self.fcx,&self.text,1.0,true);
  b.push_default(StyleProperty::FontFamily(parley::FontFamily::named("Noto Sans"))); b.push_default(StyleProperty::FontSize(19.0)); b.push_default(StyleProperty::Brush(Ink(0x1e293b))); b.push_default(StyleProperty::LineHeight(LineHeight::FontSizeRelative(1.5)));
  b.push(StyleProperty::FontWeight(PW::BOLD),0..14); b.push(StyleProperty::Brush(Ink(0x4338ca)),0..14);
  let mut l=b.build(&self.text); l.set_alignment(Alignment::Justify,AlignmentOptions::default()); l.break_all_lines(Some(580.0)); println!("tata-letak parley: {} baris {:?}",l.len(),t.elapsed()); self.layout=Some(l); }
}
impl EntityInputHandler for Doc{
 fn text_for_range(&mut self,r:Range<usize>,a:&mut Option<Range<usize>>,_:&mut Window,_:&mut Context<Self>)->Option<String>{ let b=self.u8of(r.start)..self.u8of(r.end); a.replace(self.u16of(b.start)..self.u16of(b.end)); Some(self.text[b].into()) }
 fn selected_text_range(&mut self,_:bool,_:&mut Window,_:&mut Context<Self>)->Option<UTF16Selection>{ let e=self.u16of(self.text.len()); Some(UTF16Selection{range:e..e,reversed:false}) }
 fn marked_text_range(&self,_:&mut Window,_:&mut Context<Self>)->Option<Range<usize>>{ self.marked.clone().map(|m|self.u16of(m.start)..self.u16of(m.end)) }
 fn unmark_text(&mut self,_:&mut Window,_:&mut Context<Self>){ self.marked=None }
 fn replace_text_in_range(&mut self,_:Option<Range<usize>>,t:&str,_:&mut Window,cx:&mut Context<Self>){ println!("IME/teks COMMIT {:?}",t); if let Some(m)=self.marked.take(){ self.text.replace_range(m,"") } self.text.push_str(t); self.relayout(); cx.notify() }
 fn replace_and_mark_text_in_range(&mut self,_:Option<Range<usize>>,t:&str,_:Option<Range<usize>>,_:&mut Window,cx:&mut Context<Self>){ println!("IME PREEDIT {:?}",t); if let Some(m)=self.marked.take(){ self.text.replace_range(m,"") } let s=self.text.len(); self.text.push_str(t); if !t.is_empty(){ self.marked=Some(s..self.text.len()) } self.relayout(); cx.notify() }
 fn bounds_for_range(&mut self,_:Range<usize>,b:Bounds<Pixels>,_:&mut Window,_:&mut Context<Self>)->Option<Bounds<Pixels>>{ let l=self.layout.as_ref()?; let c=PCursor::from_byte_index(l,self.text.len(),Affinity::Downstream).geometry(l,2.0); Some(Bounds::new(b.origin+point(px(60.+c.x0 as f32),px(60.+c.y0 as f32)),size(px(2.),px(24.)))) }
 fn character_index_for_point(&mut self,_:Point<Pixels>,_:&mut Window,_:&mut Context<Self>)->Option<usize>{ None }
}
struct Page{ doc:Entity<Doc> }
impl Element for Page{ type RequestLayoutState=(); type PrepaintState=Vec<(String,Bounds<Pixels>)>;
 fn id(&self)->Option<ElementId>{ Some("halaman".into()) } fn source_location(&self)->Option<&'static std::panic::Location<'static>>{None}
 fn a11y_role(&self)->Option<accesskit::Role>{ Some(accesskit::Role::MultilineTextInput) }
 fn write_a11y_info(&self,n:&mut accesskit::Node){ n.set_label("Halaman dokumen"); }
 fn a11y_synthetic_children(&mut self,p:&mut Self::PrepaintState,b:&mut A11ySubtreeBuilder){ for (i,(t,_)) in p.iter().enumerate(){ let id=b.synthetic_node_id(i); let mut n=accesskit::Node::new(accesskit::Role::TextRun); n.set_value(t.clone()); n.set_character_lengths(t.chars().map(|c|c.len_utf8() as u8).collect::<Vec<_>>()); n.set_word_starts(vec![0u8]); b.push_child(id,n); if i+1==p.len(){ let pos=accesskit::TextPosition{node:id,character_index:t.chars().count()}; b.parent_node().set_text_selection(accesskit::TextSelection{anchor:pos,focus:pos}); } } }
 fn request_layout(&mut self,_:Option<&GlobalElementId>,_:Option<&InspectorElementId>,w:&mut Window,cx:&mut App)->(LayoutId,()){ let mut s=Style::default(); s.size.width=px(700.).into(); s.size.height=px(660.).into(); (w.request_layout(s,[],cx),()) }
 fn prepaint(&mut self,_:Option<&GlobalElementId>,_:Option<&InspectorElementId>,b:Bounds<Pixels>,_:&mut (),_:&mut Window,cx:&mut App)->Self::PrepaintState{ let d=self.doc.read(cx); let l=d.layout.as_ref().unwrap(); l.lines().map(|ln|(d.text[ln.text_range()].to_string(),b)).collect() }
 fn paint(&mut self,_:Option<&GlobalElementId>,_:Option<&InspectorElementId>,b:Bounds<Pixels>,_:&mut (),_:&mut Self::PrepaintState,w:&mut Window,cx:&mut App){
  let fh=self.doc.read(cx).fh.clone(); w.handle_input(&fh,ElementInputHandler::new(b,self.doc.clone()),cx);
  let r=Corners::all(px(10.)); w.paint_drop_shadows(b,r,&[BoxShadow{color:hsla(0.6,0.4,0.1,0.33),offset:point(px(0.),px(6.)),blur_radius:px(24.),spread_radius:px(0.),inset:false}]);
  w.paint_quad(fill(b,gpui::white()).corner_radii(r)); let o=b.origin+point(px(60.),px(60.)); let ts=cx.text_system().clone();
  self.doc.update(cx,|d,_|{ let l=d.layout.as_ref().unwrap();
   for (r,_) in PSel::new(PCursor::from_byte_index(l,60,Affinity::Downstream),PCursor::from_byte_index(l,190,Affinity::Downstream)).geometry(l){ w.paint_quad(fill(Bounds::new(o+point(px(r.x0 as f32),px(r.y0 as f32)),size(px((r.x1-r.x0) as f32),px((r.y1-r.y0) as f32))),rgba(0x0ea5e93c))); }
   let mut n=0; for ln in l.lines(){ for it in ln.items(){ if let PositionedLayoutItem::GlyphRun(g)=it { let run=g.run(); let f=run.font(); let key=(f.data.id(),f.index);
     let fid=*d.fonts.entry(key).or_insert_with(||{ use skrifa::{MetadataProvider,string::StringId}; let fr=skrifa::FontRef::from_index(f.data.as_ref(),f.index).unwrap(); let fam=fr.localized_strings(StringId::FAMILY_NAME).english_or_first().unwrap().to_string(); let at=fr.attributes(); let mut gf=font(fam.clone()); gf.weight=FontWeight(at.weight.value()); let id=ts.resolve_font(&gf); println!("font {fam} {} -> {:?} ({:?})",at.weight.value(),id,ts.get_font_for_id(id).map(|x|x.family)); id });
     for gl in g.positioned_glyphs(){ n+=1; let _=w.paint_glyph(o+point(px(gl.x),px(gl.y)),fid,GlyphId(gl.id as u32),px(run.font_size()),rgb(g.style().brush.0).into()); } } } }
   let c=PCursor::from_byte_index(l,d.text.len(),Affinity::Downstream).geometry(l,2.0); w.paint_quad(fill(Bounds::new(o+point(px(c.x0 as f32),px(c.y0 as f32)),size(px(2.),px((c.y1-c.y0) as f32))),rgb(0xdc2626))); println!("cat {n} glif"); });
 } }
struct Root{doc:Entity<Doc>}
impl Render for Root{ fn render(&mut self,_:&mut Window,cx:&mut Context<Self>)->impl IntoElement{ let fh=self.doc.read(cx).fh.clone(); div().size_full().flex().flex_col().bg(rgb(0xe9edf5)).child(div().h(px(64.)).w_full().flex().items_center().justify_center().text_color(gpui::white()).bg(linear_gradient(90.,linear_color_stop(rgb(0x4338ca),0.),linear_color_stop(rgb(0x0ea5e9),1.))).child("Pita alat (GPUI)")).child(div().track_focus(&fh).flex_1().flex().justify_center().pt(px(18.)).child(Page{doc:self.doc.clone()})) } }
fn main(){ gpui_platform::application().run(|cx:&mut App|{ let b=Bounds::new(point(px(0.),px(0.)),size(px(1000.),px(760.)));
 let h=cx.open_window(WindowOptions{window_bounds:Some(WindowBounds::Windowed(b)),titlebar:Some(TitlebarOptions{title:Some("cek-kanvas".into()),..Default::default()}),..Default::default()},|w,cx|{
  let doc=cx.new(|cx|{ let mut d=Doc{text:"Judul Dokumen. Paragraf ini diratakan kiri-kanan oleh parley lalu glifnya digambar GPUI lewat paint_glyph. Teks campuran arah: مرحبا بالعالم lalu kembali ke Latin; ligatur office affine; 日本語のテキスト dan हिन्दी. Kalimat tambahan supaya baris cukup banyak untuk menguji perataan dan pemenggalan baris pada lebar kolom yang tetap. ".into(),marked:None,fh:cx.focus_handle(),fcx:FontContext::new(),lcx:LayoutContext::new(),layout:None,fonts:HashMap::new()}; d.relayout(); d });
  let fh=doc.read(cx).fh.clone(); w.focus(&fh,cx); cx.new(|_|Root{doc}) });
 cx.spawn(async move |cx|{ let h=h.await.unwrap(); loop{ cx.background_executor().timer(std::time::Duration::from_secs(6)).await; let r=h.update(cx,|_,w,_|{ println!("a11y aktif={} pohon={}",w.is_a11y_active(),w.debug_a11y_tree_json().map(|s|s.chars().take(900).collect::<String>()).unwrap_or_default()); }); if r.is_err(){break} } }).detach();
 cx.activate(true); }); }
