use std::{fs,panic,time::Instant};
fn main(){ panic::set_hook(Box::new(|_|{}));
 let dir=std::env::args().nth(1).unwrap(); for k in ["rdocx","ooxmlsdk","docxrs","docxrust"]{fs::create_dir_all(format!("out/{k}")).unwrap();}
 let mut v:Vec<_>=fs::read_dir(&dir).unwrap().map(|e|e.unwrap().path()).filter(|p|p.extension().map_or(false,|e|e=="docx")).collect(); v.sort();
 for p in v { let n=p.file_name().unwrap().to_string_lossy().to_string(); let ps=p.to_string_lossy().to_string();
  let t=Instant::now(); let a=panic::catch_unwind(||->Result<(),String>{ let mut d=rdocx::Document::open(&ps).map_err(|e|e.to_string())?; d.add_paragraph("UJI-SUNTING"); d.save(format!("out/rdocx/{n}")).map_err(|e|e.to_string())?; Ok(())}); let ta=t.elapsed();
  let b=panic::catch_unwind(||->Result<(),String>{ use ooxmlsdk::parts::wordprocessing_document::WordprocessingDocument as W; let mut d=W::new_from_file(&ps).map_err(|e|e.to_string())?; let m=d.main_document_part().map_err(|e|format!("{e:?}"))?; m.root_element_mut(&mut d).map_err(|e|e.to_string())?; d.save_as_file(format!("out/ooxmlsdk/{n}")).map_err(|e|e.to_string())?; Ok(())});
  let c=panic::catch_unwind(||->Result<(),String>{ let d=docx_rs::read_docx(&fs::read(&ps).unwrap()).map_err(|e|format!("{e:?}"))?; let f=fs::File::create(format!("out/docxrs/{n}")).unwrap(); d.build().pack(f).map_err(|e|format!("{e:?}"))?; Ok(())});
  let e=panic::catch_unwind(||->Result<(),String>{ let f=docx_rust::DocxFile::from_file(&ps).map_err(|e|format!("{e:?}"))?; let mut d=f.parse().map_err(|e|format!("{e:?}"))?; d.write_file(format!("out/docxrust/{n}")).map_err(|e|format!("{e:?}"))?; Ok(())});
  let s=|r:std::thread::Result<Result<(),String>>|match r{Ok(Ok(()))=>"ok".into(),Ok(Err(e))=>format!("galat:{}",e.chars().take(70).collect::<String>().replace('\t'," ").replace('\n'," ")),Err(_)=>"PANIK".to_string()};
  println!("{n}\t{}\t{}\t{}\t{}\t{}",s(a),s(b),s(c),s(e),ta.as_millis()); } }
