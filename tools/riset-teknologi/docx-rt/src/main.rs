use std::fs;
fn main(){
  let a="asal.docx";
  let r=std::panic::catch_unwind(||{ let mut d=rdocx::Document::open(a).unwrap(); d.save("rdocx-utuh.docx").unwrap(); let mut m=std::collections::HashMap::new(); m.insert("Teks","Kata"); let mut d=rdocx::Document::open(a).unwrap(); d.replace_all(&m); d.save("rdocx-sunting.docx").unwrap(); }); println!("rdocx {:?}",r.is_ok());
  let r=std::panic::catch_unwind(||{ use ooxmlsdk::parts::wordprocessing_document::WordprocessingDocument as W; let d=W::new_from_file(a).unwrap(); d.save_as_file("ooxmlsdk-malas.docx").unwrap(); let mut d=W::new_from_file(a).unwrap(); let m=d.main_document_part().unwrap(); { let r=m.root_element_mut(&mut d).unwrap(); let _=&r; } if let Ok(st)=m.style_definitions_part(&d).ok_or(()) { let _=st.root_element_mut(&mut d); } d.save_as_file("ooxmlsdk-ketik.docx").unwrap(); }); println!("ooxmlsdk {:?}",r.is_ok());
  let r=std::panic::catch_unwind(||{ let d=docx_rs::read_docx(&fs::read(a).unwrap()).unwrap(); let f=fs::File::create("docx-rs.docx").unwrap(); d.build().pack(f).unwrap(); }); println!("docx-rs {:?}",r.is_ok());
  let r=std::panic::catch_unwind(||{ let f=docx_rust::DocxFile::from_file(a).unwrap(); let mut d=f.parse().unwrap(); d.write_file("docx-rust.docx").unwrap(); }); println!("docx-rust {:?}",r.is_ok());
}
