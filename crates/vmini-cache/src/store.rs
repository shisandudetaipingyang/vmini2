use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BookMeta { pub book_id: String, pub title: String, pub author: String, pub chapter_count: u32, pub cur_chapter: u32, pub cur_page: u32, pub updated_at: u64 }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThoughtNote { pub id: String, pub book_id: String, pub chapter_idx: u32, pub char_start: u32, pub char_len: u32, pub quote: String, pub content: String, pub is_local_draft: bool }
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MutationOp { UpdateProgress { book_id: String, chapter_idx: u32, page_no: u32, ts: u64 }, AddHighlight { book_id: String, chapter_idx: u32, char_start: u32, char_len: u32 }, PostThought { note: ThoughtNote } }

pub struct LocalStore { root: PathBuf, books: Vec<BookMeta>, thoughts: Vec<ThoughtNote>, pending_mutations: Vec<MutationOp>, dirty_flush: bool }

fn esc(s: &str) -> String { s.replace('\\', "\\\\").replace('\t', "\\t").replace('\n', "\\n").replace('\r', "\\r") }
fn unesc(s: &str) -> Option<String> { let mut o=String::new(); let mut e=false; for c in s.chars(){ if e { o.push(match c{'t'=>'\t','n'=>'\n','r'=>'\r','\\'=>'\\',_=>return None}); e=false; } else if c=='\\' {e=true} else {o.push(c)} } if e {None} else {Some(o)} }
fn crc32(b: &[u8]) -> u32 { let mut c=0xffff_ffffu32; for &x in b { c^=x as u32; for _ in 0..8 { c=if c&1!=0 {(c>>1)^0xedb8_8320} else {c>>1}; } } !c }
fn split(s:&str)->Option<Vec<String>> { s.split('\t').map(unesc).collect() }
fn op_line(op:&MutationOp)->String { match op { MutationOp::UpdateProgress{book_id,chapter_idx,page_no,ts}=>format!("U\t{}\t{}\t{}\t{}",esc(book_id),chapter_idx,page_no,ts), MutationOp::AddHighlight{book_id,chapter_idx,char_start,char_len}=>format!("H\t{}\t{}\t{}\t{}",esc(book_id),chapter_idx,char_start,char_len), MutationOp::PostThought{note}=>format!("T\t{}\t{}\t{}\t{}\t{}\t{}\t{}",esc(&note.id),esc(&note.book_id),note.chapter_idx,note.char_start,note.char_len,esc(&note.quote),esc(&note.content))+&format!("\t{}",if note.is_local_draft{1}else{0}) } }
fn parse_op(s:&str)->Option<MutationOp>{ let p=split(s)?; match p.first()?.as_str(){"U" if p.len()==5=>Some(MutationOp::UpdateProgress{book_id:p[1].clone(),chapter_idx:p[2].parse().ok()?,page_no:p[3].parse().ok()?,ts:p[4].parse().ok()?}),"H" if p.len()==5=>Some(MutationOp::AddHighlight{book_id:p[1].clone(),chapter_idx:p[2].parse().ok()?,char_start:p[3].parse().ok()?,char_len:p[4].parse().ok()?}),"T" if p.len()==9=>Some(MutationOp::PostThought{note:ThoughtNote{id:p[1].clone(),book_id:p[2].clone(),chapter_idx:p[3].parse().ok()?,char_start:p[4].parse().ok()?,char_len:p[5].parse().ok()?,quote:p[6].clone(),content:p[7].clone(),is_local_draft:p[8].parse::<u8>().ok()?!=0}}),_=>None} }

impl LocalStore {
 pub fn open(root:&Path)->io::Result<Self>{ fs::create_dir_all(root.join("chapters"))?; let mut s=Self{root:root.to_path_buf(),books:Vec::new(),thoughts:Vec::new(),pending_mutations:Vec::new(),dirty_flush:false}; if let Ok(f)=File::open(root.join("catalog.tsv")){ for l in BufReader::new(f).lines().flatten(){ if let Some(p)=split(&l){if p.len()==7 {if let (Ok(a),Ok(b),Ok(c),Ok(d))=(p[3].parse(),p[4].parse(),p[5].parse(),p[6].parse()){s.books.push(BookMeta{book_id:p[0].clone(),title:p[1].clone(),author:p[2].clone(),chapter_count:a,cur_chapter:b,cur_page:c,updated_at:d});}}}}} if let Ok(f)=File::open(root.join("mutations.log")){ for l in BufReader::new(f).lines().flatten(){let mut q=l.splitn(2,' ');let h=q.next();let body=q.next();if let(Some(h),Some(body))=(h,body){if h.len()==8 && u32::from_str_radix(h,16).ok()==Some(crc32(body.as_bytes())){if let Some(op)=parse_op(body){s.apply(&op);}}}}} Ok(s) }
 fn apply(&mut self,op:&MutationOp){match op{MutationOp::UpdateProgress{book_id,chapter_idx,page_no,ts}=>{if let Some(b)=self.books.iter_mut().find(|b|b.book_id==*book_id){b.cur_chapter=*chapter_idx;b.cur_page=*page_no;b.updated_at=*ts}},MutationOp::PostThought{note}=>self.thoughts.push(note.clone()),MutationOp::AddHighlight{..}=>{}}}
 pub fn upsert_book(&mut self,b:BookMeta){if let Some(x)=self.books.iter_mut().find(|x|x.book_id==b.book_id){*x=b}else{self.books.push(b)}self.dirty_flush=true}
 pub fn books(&self)->&[BookMeta]{&self.books}
 pub fn search_local_books(&self,q:&str)->Vec<&BookMeta>{self.books.iter().filter(|b|b.title.contains(q)||b.author.contains(q)).collect()}
 pub fn save_chapter_blob(&self,id:&str,idx:u32,html:&str)->io::Result<()>{let p=self.root.join("chapters").join(format!("{}_{}.html",esc(id),idx));let t=p.with_extension("tmp");fs::write(&t,html)?;fs::rename(t,p)}
 pub fn load_chapter_blob(&self,id:&str,idx:u32)->io::Result<String>{fs::read_to_string(self.root.join("chapters").join(format!("{}_{}.html",esc(id),idx)))}
 pub fn record_mutation_fast(&mut self,op:MutationOp){self.apply(&op);self.pending_mutations.push(op);self.dirty_flush=true}
 pub fn thoughts_for_chapter(&self,id:&str,idx:u32)->Vec<&ThoughtNote>{self.thoughts.iter().filter(|n|n.book_id==id&&n.chapter_idx==idx).collect()}
 pub fn flush_idle(&mut self)->io::Result<usize>{if !self.dirty_flush{return Ok(0)} let p=self.root.join("catalog.tsv");let t=p.with_extension("tmp");let mut f=File::create(&t)?;for b in &self.books{writeln!(f,"{}\t{}\t{}\t{}\t{}\t{}\t{}",esc(&b.book_id),esc(&b.title),esc(&b.author),b.chapter_count,b.cur_chapter,b.cur_page,b.updated_at)?;}f.sync_all()?;fs::rename(t,p)?;let mut l=OpenOptions::new().create(true).append(true).open(self.root.join("mutations.log"))?;for op in &self.pending_mutations{let x=op_line(op);writeln!(l,"{:08x} {}",crc32(x.as_bytes()),x)?;}l.sync_all()?;let n=self.pending_mutations.len();self.pending_mutations.clear();self.dirty_flush=false;Ok(n)}
 pub fn take_pending_for_sync(&self)->&[MutationOp]{&self.pending_mutations}
 pub fn ack_synced(&mut self,count:usize){let n=count.min(self.pending_mutations.len());self.pending_mutations.drain(..n);}
}
