//! Shapes, blends, watermarks and the older kind of drawings, as they look in a PDF file. Where Word's own files
//! were measured, their numbers are what is expected.
mod util;
use util::{looks::*, *};
use write_layout::What;
use write_session::Session;

/// A shape 100 points wide and high, 100 points from the top and left of the page, as a paragraph.
fn shape(props: &str, more: &str) -> String {
    sized((100.0, 100.0), props, more)
}

fn sized((w, h): (f32, f32), props: &str, more: &str) -> String {
    let emu = |v: f32| (v * 12_700.0) as i64;
    format!(
        "<w:p><w:r><w:drawing><wp:anchor distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\" relativeHeight=\"1\" behindDoc=\"0\">\
         <wp:positionH relativeFrom=\"page\"><wp:posOffset>1270000</wp:posOffset></wp:positionH>\
         <wp:positionV relativeFrom=\"page\"><wp:posOffset>1270000</wp:posOffset></wp:positionV>\
         <wp:extent cx=\"{}\" cy=\"{}\"/><wp:wrapNone/><wp:docPr id=\"1\" name=\"x\"/><a:graphic><a:graphicData uri=\"u\">\
         <wps:wsp><wps:spPr>{props}</wps:spPr>{more}</wps:wsp></a:graphicData></a:graphic></wp:anchor></w:drawing></w:r></w:p>",
        emu(w),
        emu(h)
    )
}

const RED: &str = "<a:solidFill><a:srgbClr val=\"FF0000\"/></a:solidFill>";

fn preset(name: &str, values: &str) -> String {
    format!("<a:prstGeom prst=\"{name}\"><a:avLst>{values}</a:avLst></a:prstGeom>")
}

fn look(body: &str) -> Seen {
    seen(&mut open(body))
}

#[track_caller]
fn near(have: [u8; 3], want: [u8; 3], by: u8) {
    assert!(have.iter().zip(want).all(|(a, b)| a.abs_diff(b) <= by), "{have:?} instead of {want:?}");
}

#[test]
fn a_shape_has_the_outline_that_its_name_stands_for() {
    // The head of an arrow begins in the middle and is as high as the shape, its shaft is half as high.
    let arrow = look(&shape(&(preset("rightArrow", "") + RED), ""));
    let places = [(110.0, 150.0), (110.0, 110.0), (153.0, 110.0), (195.0, 110.0), (195.0, 150.0)];
    assert_eq!(arrow.all(&places), ["red", "white", "red", "white", "red"]);
    // The document can move the points that a shape allows to be moved.
    let long = preset("rightArrow", "<a:gd name=\"adj1\" fmla=\"val 20000\"/><a:gd name=\"adj2\" fmla=\"val 90000\"/>");
    let places = [(105.0, 150.0), (105.0, 135.0), (125.0, 135.0), (113.0, 110.0)];
    assert_eq!(look(&shape(&(long + RED), "")).all(&places), ["red", "white", "red", "red"]);
    // Upside down, a triangle has its tip below.
    let flipped = format!("<a:xfrm flipV=\"1\"/>{}{RED}", preset("triangle", ""));
    let places = [(105.0, 105.0), (195.0, 105.0), (150.0, 190.0), (110.0, 190.0)];
    assert_eq!(look(&shape(&flipped, "")).all(&places), ["red", "red", "red", "white"]);
}

#[test]
fn a_document_can_define_a_shape_of_its_own() {
    // Half a circle that stands on the lower edge, and beside it a box that a guide places.
    let own = "<a:custGeom><a:avLst/><a:gdLst><a:gd name=\"far\" fmla=\"*/ w 9 10\"/></a:gdLst><a:pathLst>\
        <a:path w=\"200\" h=\"200\"><a:moveTo><a:pt x=\"0\" y=\"200\"/></a:moveTo>\
        <a:arcTo wR=\"100\" hR=\"100\" stAng=\"10800000\" swAng=\"10800000\"/><a:close/></a:path>\
        <a:path><a:moveTo><a:pt x=\"far\" y=\"t\"/></a:moveTo><a:lnTo><a:pt x=\"r\" y=\"t\"/></a:lnTo>\
        <a:lnTo><a:pt x=\"r\" y=\"hd4\"/></a:lnTo><a:lnTo><a:pt x=\"far\" y=\"hd4\"/></a:lnTo><a:close/></a:path>\
        </a:pathLst></a:custGeom>";
    let page = look(&shape(&format!("{own}{RED}"), ""));
    let places = [(150.0, 155.0), (150.0, 145.0), (105.0, 155.0), (105.0, 197.0), (195.0, 120.0), (185.0, 120.0)];
    assert_eq!(page.all(&places), ["red", "white", "white", "red", "red", "white"]);
}

fn blend(stops: &[(u32, u8)], run: &str) -> String {
    let stop = |(at, v): &(u32, u8)| format!("<a:gs pos=\"{at}\"><a:srgbClr val=\"{v:02X}{v:02X}{v:02X}\"/></a:gs>");
    let stops: String = stops.iter().map(stop).collect();
    format!("{}<a:gradFill rotWithShape=\"1\"><a:gsLst>{stops}</a:gsLst>{run}</a:gradFill>", preset("rect", ""))
}

#[test]
fn colours_go_over_into_each_other() {
    let grey = |v: u8| [v; 3];
    let ends = [(0, 0), (50_000, 50), (100_000, 250)];
    let down = look(&shape(&blend(&ends, "<a:lin ang=\"5400000\"/>"), ""));
    near(down.rgb(110.0, 125.0), grey(25), 3);
    near(down.rgb(190.0, 125.0), grey(25), 3);
    near(down.rgb(150.0, 175.0), grey(150), 3);
    // Word measures a way across the corners by how far the corners are from each other in that direction.
    let across = look(&sized((200.0, 100.0), &blend(&[(0, 0), (100_000, 200)], "<a:lin ang=\"2700000\"/>"), ""));
    near(across.rgb(101.0, 101.0), grey(1), 4);
    near(across.rgb(200.0, 150.0), grey(100), 4);
    near(across.rgb(298.0, 198.0), grey(198), 4);
    // In Word's files the circle reaches the corners, and what is told as a rectangle runs in frames.
    let round = "<a:path path=\"circle\"><a:fillToRect l=\"50000\" t=\"50000\" r=\"50000\" b=\"50000\"/></a:path>";
    let round = look(&shape(&blend(&[(0, 0), (100_000, 200)], round), ""));
    near(round.rgb(150.0, 150.0), grey(2), 4);
    near(round.rgb(199.0, 150.0), grey(140), 4);
    near(round.rgb(199.0, 199.0), grey(198), 4);
    let frames = "<a:path path=\"rect\"><a:fillToRect l=\"50000\" t=\"50000\" r=\"50000\" b=\"50000\"/></a:path>";
    let frames = look(&shape(&blend(&[(0, 0), (100_000, 200)], frames), ""));
    near(frames.rgb(175.0, 150.0), grey(100), 5);
    near(frames.rgb(175.0, 125.0), grey(100), 5);
    near(frames.rgb(199.0, 150.0), grey(197), 5);
}

#[test]
fn a_blend_turns_with_its_shape_if_it_should() {
    let turned =
        blend(&[(0, 0), (100_000, 200)], "<a:lin ang=\"0\"/>").replacen("<a:", "<a:xfrm rot=\"5400000\"/><a:", 1);
    let page = look(&shape(&turned, ""));
    near(page.rgb(150.0, 110.0), [20; 3], 4);
    near(page.rgb(150.0, 190.0), [180; 3], 4);
    let page = look(&shape(&turned.replace("rotWithShape=\"1\"", "rotWithShape=\"0\""), ""));
    near(page.rgb(110.0, 150.0), [20; 3], 4);
}

/// A document with a picture of four colours in it. `body` gets the number under which it is known.
fn with_picture(body: impl Fn(&str) -> String) -> Session {
    changed(&with_quarters("<w:p/>"), "word/document.xml", |xml, _| {
        let id = xml.split("r:embed=\"").nth(1).unwrap().split('"').next().unwrap();
        let (start, rest) = xml.split_once("<w:body>").unwrap();
        let end = rest.find("<w:sectPr").unwrap();
        format!("{start}<w:body>{}{}", body(id), &rest[end..])
    })
}

#[test]
fn a_picture_fills_a_shape() {
    let fill = |how: &str, kind: &str| {
        let how = how.to_string();
        let kind = kind.to_string();
        with_picture(move |id| {
            let fill = format!("<a:blipFill><a:blip r:embed=\"{id}\"/>{how}</a:blipFill>");
            shape(&(preset(&kind, "") + &fill), "")
        })
    };
    let quarters = [(125.0, 125.0), (175.0, 125.0), (125.0, 175.0), (175.0, 175.0)];
    let stretched = "<a:stretch><a:fillRect/></a:stretch>";
    let page = seen(&mut fill(stretched, "ellipse"));
    assert_eq!(page.all(&quarters), ["red", "green", "blue", "yellow"]);
    assert_eq!(page.all(&[(103.0, 103.0), (197.0, 197.0)]), ["white"; 2], "only what is inside of the outline shows");
    // Moved to the right by half of the shape: there is nothing on the left.
    let moved = "<a:stretch><a:fillRect l=\"50000\"/></a:stretch>";
    let places = [(125.0, 125.0), (160.0, 125.0), (190.0, 125.0), (190.0, 175.0)];
    assert_eq!(seen(&mut fill(moved, "rect")).all(&places), ["white", "red", "green", "yellow"]);
    // The file says that it is 72 points large.
    let tiles = seen(&mut fill("<a:tile sx=\"50000\" sy=\"50000\"/>", "rect"));
    let places = [(109.0, 109.0), (127.0, 109.0), (145.0, 109.0), (163.0, 109.0), (109.0, 127.0), (199.0, 101.0)];
    assert_eq!(tiles.all(&places), ["red", "green", "red", "green", "blue", "green"]);
}

#[test]
fn a_picture_has_an_outline_and_a_turn_of_its_own() {
    let mut s = with(&with_quarters("<w:p/>"), "prst=\"rect\"", "prst=\"ellipse\"");
    let places = [(75.0, 75.0), (95.0, 95.0), (120.0, 95.0), (141.0, 141.0)];
    assert_eq!(seen(&mut s).all(&places), ["white", "red", "green", "white"]);
}

#[test]
fn a_picture_is_washed_out() {
    // Word writes the same wish in one way in new drawings, and in another way in old ones.
    let shown = |[red, green, blue, yellow]: [[u8; 3]; 4]| {
        // In Word's files, 0 becomes 205 and what is full stays so.
        near(red, [255, 205, 205], 2);
        near(green, [205, 255, 205], 2);
        near(blue, [205, 205, 255], 2);
        near(yellow, [255, 255, 205], 2);
    };
    let mut s = changed(&with_quarters("<w:p/>"), "word/document.xml", |xml, _| {
        let (start, rest) = xml.split_once("<a:blip ").unwrap();
        let end = rest.find('>').unwrap();
        let open = rest[..end].trim_end_matches('/');
        let rest = rest[end + 1..].trim_start_matches("</a:blip>");
        format!("{start}<a:blip {open}><a:lum bright=\"70000\" contrast=\"-70000\"/></a:blip>{rest}")
    });
    let corners =
        |page: Seen| [(80.0, 80.0), (136.0, 80.0), (80.0, 136.0), (136.0, 136.0)].map(|(x, y)| page.rgb(x, y));
    shown(corners(seen(&mut s)));
    let mut s = with_picture(|id| {
        format!(
            "<w:p><w:r><w:pict><v:shape style=\"width:72pt;height:72pt\"><v:imagedata r:id=\"{id}\" gain=\"19661f\" \
             blacklevel=\"22938f\"/></v:shape></w:pict></w:r></w:p>"
        )
    });
    shown(corners(seen(&mut s)));
}

fn older(drawing: &str) -> Seen {
    look(&format!("<w:p><w:r><w:pict>{drawing}</w:pict></w:r></w:p>"))
}

const AT_100: &str = "position:absolute;margin-left:100pt;margin-top:100pt;\
    mso-position-horizontal-relative:page;mso-position-vertical-relative:page";

#[test]
fn older_drawings_can_be_groups() {
    // The group counts from 1000, 1000 and is 200 units wide, so that one of its units is half a point.
    let page = older(&format!(
        "<v:group style=\"{AT_100};width:100pt;height:100pt\" coordorigin=\"1000,1000\" coordsize=\"200,200\">\
         <v:rect style=\"position:absolute;left:1000;top:1000;width:100;height:40\" fillcolor=\"red\" stroked=\"f\"/>\
         <v:group style=\"position:absolute;left:1100;top:1100;width:100;height:100\" coordsize=\"10,10\">\
         <v:oval style=\"position:absolute;left:0;top:0;width:10;height:10\" fillcolor=\"#00f\" stroked=\"f\"/></v:group>\
         <v:line from=\"1000,1190\" to=\"1100,1190\" strokecolor=\"#0f0\" strokeweight=\"4pt\"/></v:group>"
    ));
    let places = [(105.0, 105.0), (145.0, 117.0), (145.0, 123.0), (155.0, 105.0)];
    assert_eq!(page.all(&places), ["red", "red", "white", "white"]);
    assert_eq!(page.all(&[(175.0, 175.0), (152.0, 152.0), (120.0, 195.0)]), ["blue", "white", "green"]);
}

#[test]
fn older_drawings_have_paths_and_names() {
    let path = |attributes: &str| {
        older(&format!(
            "<v:shape style=\"{AT_100};width:100pt;height:100pt\" fillcolor=\"red\" stroked=\"f\" {attributes}/>"
        ))
    };
    // An empty place stands for 0. The box is drawn along its left and lower edge.
    let corner = path("coordsize=\"200,200\" path=\"m,l,200r200,l200,160,40,160,40,xe\"");
    let places = [(110.0, 150.0), (150.0, 190.0), (150.0, 150.0), (190.0, 110.0)];
    assert_eq!(corner.all(&places), ["red", "red", "white", "white"]);
    // Half an ellipse, from the left over the top to the right.
    let half = path("coordsize=\"200,200\" path=\"wa,,200,200,,100,200,100xe\"");
    assert_eq!(half.all(&[(150.0, 110.0), (150.0, 160.0), (103.0, 103.0)]), ["red", "white", "white"]);
    let star = path("type=\"#_x0000_t12\"");
    assert_eq!(star.all(&[(150.0, 105.0), (110.0, 110.0), (150.0, 150.0)]), ["red", "white", "red"]);
}

#[test]
fn older_blends_run_up_unless_told_otherwise() {
    let fill = |more: &str| {
        older(&format!(
            "<v:rect style=\"{AT_100};width:100pt;height:100pt\" fillcolor=\"black\" stroked=\"f\">\
             <v:fill color2=\"#c8c8c8\" type=\"gradient\" {more}/></v:rect>"
        ))
    };
    // Word writes 90 degrees of one format as 0 of the other, from the first colour at the top with a focus of 100%.
    let page = fill("focus=\"100%\"");
    near(page.rgb(150.0, 110.0), [20; 3], 4);
    near(page.rgb(150.0, 190.0), [180; 3], 4);
    let page = fill("angle=\"90\" focus=\"50%\"");
    near(page.rgb(101.0, 150.0), [4; 3], 5);
    near(page.rgb(150.0, 150.0), [198; 3], 5);
    near(page.rgb(199.0, 150.0), [4; 3], 5);
}

#[test]
fn a_watermark_fills_its_shape() {
    // The letters of this one were measured in a file that Word wrote: 504.6 wide and 56 high.
    let page = older(
        "<v:shape type=\"#_x0000_t136\" style=\"position:absolute;margin-left:40pt;margin-top:200pt;width:511.35pt;\
         height:60.15pt;mso-position-horizontal-relative:page;mso-position-vertical-relative:page\" fillcolor=\"red\" \
         stroked=\"f\"><v:textpath style=\"font-family:&quot;Arial&quot;;font-size:1pt\" string=\"Réanalyse en cours\"/>\
         </v:shape>",
    );
    let [left, top, right, bottom] = page.extent();
    assert!((right - left - 504.58).abs() < 2.0, "{left} to {right}");
    assert!((bottom - top - 55.95).abs() < 2.0, "{top} to {bottom}");
    assert!(left > 40.0 && right < 551.4 && top > 200.0 && bottom < 260.2, "{left}, {top} to {right}, {bottom}");
}

#[test]
fn lines_can_have_heads() {
    // The head is three times as long and wide as the line, and the line does not stand out of it.
    let line = |tips: &str| {
        let line = format!("<a:ln w=\"76200\">{RED}{tips}</a:ln>");
        look(&sized((100.0, 0.0), &(preset("line", "") + &line), ""))
    };
    let places = [(120.0, 100.0), (184.0, 93.5), (195.0, 104.0), (199.0, 98.0), (102.0, 94.0)];
    assert_eq!(line("").all(&places), ["red", "white", "white", "red", "white"]);
    assert_eq!(line("<a:tailEnd type=\"triangle\"/>").all(&places), ["red", "red", "white", "white", "white"]);
    let page = older(&format!(
        "<v:line style=\"{AT_100}\" from=\"100pt,100pt\" to=\"200pt,100pt\" strokecolor=\"red\" strokeweight=\"6pt\">\
         <v:stroke startarrow=\"block\"/></v:line>"
    ));
    assert_eq!(page.all(&[(116.0, 93.5), (101.0, 98.0), (199.0, 98.0)]), ["red", "white", "red"]);
}

#[test]
fn a_rule_takes_the_width_of_the_text() {
    let rule = |more: &str| {
        older(&format!("<v:rect style=\"width:0;height:4pt\" o:hr=\"t\" fillcolor=\"red\" stroked=\"f\" {more}/>"))
            .extent()
    };
    // The text of a page has 72 points of room on both sides.
    let [left, top, right, bottom] = rule("");
    assert!((left - 72.0).abs() <= 0.5 && (right - 523.3).abs() <= 0.5, "{left} to {right}");
    assert!((bottom - top - 4.0).abs() <= 0.5);
    let [left, _, right, _] = rule("o:hrpct=\"500\" o:hralign=\"center\"");
    assert!((left - 184.8).abs() <= 0.5 && (right - 410.5).abs() <= 0.5, "{left} to {right}");
}

#[test]
fn a_shape_can_be_a_part_of_the_page() {
    let page = older(&format!(
        "<v:rect style=\"{AT_100};width:10pt;height:50pt;mso-width-percent:400;mso-width-relative:page\" \
         fillcolor=\"red\" stroked=\"f\"/>"
    ));
    let [left, _, right, _] = page.extent();
    assert!((right - left - 238.1).abs() <= 1.0, "{left} to {right}");
}

#[test]
fn text_stays_inside_of_a_round_shape() {
    let fill = "<a:solidFill><a:srgbClr val=\"FFFFFF\"/></a:solidFill>";
    let text = format!("<wps:txbx><w:txbxContent>{}</w:txbxContent></wps:txbx>", p("HHHHHHHHHHHHHHHHHHHHHHHHHHHHHHH"));
    let [left, top, right, _] = look(&shape(&(preset("ellipse", "") + fill), &text)).extent();
    // The largest square in a circle leaves 14.6 points on each side, and Word keeps 7.2 more free.
    assert!((121.8..124.0).contains(&left) && right <= 178.2 && top > 114.6 + 3.6, "{left}, {top} to {right}");
}

/// Where a red shape is, if its place counts from the paragraph or line it belongs to.
fn hung(from: &str, off: f32, before: &str, para: &str) -> [f32; 4] {
    let shape = shape(&(preset("rect", "") + RED), "")
        .replacen(
            "relativeFrom=\"page\"><wp:posOffset>1270000</wp:posOffset></wp:positionV>",
            &format!("relativeFrom=\"{from}\"><wp:posOffset>{}</wp:posOffset></wp:positionV>", (off * 12_700.0) as i64),
            1,
        )
        .replacen("<w:p>", &format!("<w:p><w:pPr>{para}</w:pPr>"), 1);
    look(&format!("{before}{shape}")).extent()
}

#[test]
fn a_shape_hangs_from_above_the_space_of_its_paragraph() {
    let spaced = "<w:spacing w:before=\"480\"/>";
    // The page has 72 points of room at the top.
    assert_eq!(hung("paragraph", 10.0, "", spaced)[1], 82.0, "the first paragraph of a document");
    let empty = "<w:p><w:pPr><w:spacing w:after=\"0\" w:line=\"400\" w:lineRule=\"exact\"/></w:pPr></w:p>";
    assert_eq!(hung("paragraph", 10.0, empty, spaced)[1], 102.0, "one below another");
    assert_eq!(hung("line", 10.0, empty, spaced)[1], 126.0, "a line begins below the space");
}

#[test]
fn a_shape_that_hangs_from_a_line_goes_where_the_line_goes() {
    // Something 50 points high takes the room where the line would have been.
    let block = sized((400.0, 50.0), &preset("rect", ""), "")
        .replace(
            "<wp:posOffset>1270000</wp:posOffset></wp:positionV>",
            "<wp:posOffset>914400</wp:posOffset></wp:positionV>",
        )
        .replace("<wp:wrapNone/>", "<wp:wrapTopAndBottom/>");
    let block = block.trim_start_matches("<w:p>").trim_end_matches("</w:p>").to_string();
    let with_block = |from: &str| {
        let shape = shape(&(preset("rect", "") + RED), "")
            .replacen(
                "relativeFrom=\"page\"><wp:posOffset>1270000</wp:posOffset></wp:positionV>",
                &format!("relativeFrom=\"{from}\"><wp:posOffset>0</wp:posOffset></wp:positionV>"),
                1,
            )
            .replacen("<w:p>", &format!("<w:p>{block}"), 1);
        look(&shape).extent()[1]
    };
    assert_eq!(with_block("line"), 122.0);
    assert_eq!(with_block("paragraph"), 72.0);
}

#[test]
fn a_share_of_nothing_leaves_the_size_as_it_is() {
    let share = "<wp14:sizeRelH relativeFrom=\"page\"><wp14:pctWidth>0</wp14:pctWidth></wp14:sizeRelH></wp:anchor>";
    let body = shape(&(preset("rect", "") + RED), "").replace("</wp:anchor>", share);
    assert_eq!(look(&body).extent(), [100.0, 100.0, 200.0, 200.0]);
}

#[test]
fn a_shape_takes_its_look_from_the_theme() {
    // The first colour of the theme is darkened or lightened by the second and third way to fill something.
    let s = open(&shape(&preset("rect", ""), STYLE));
    let mut s = changed(&s, "word/document.xml", |xml, package| {
        let part = package.add_part("word/theme/theme", "xml", "application/xml", THEME.into()).unwrap();
        package.add_rel("word/document.xml", "theme", &part, false).unwrap();
        xml
    });
    let page = seen(&mut s);
    near(page.rgb(150.0, 110.0), [0, 20, 0], 4);
    near(page.rgb(150.0, 190.0), [0, 180, 0], 4);
    // The second line of the theme is 6 points wide, and half of it is outside.
    near(page.rgb(98.0, 150.0), [0, 0, 255], 2);
    near(page.rgb(102.0, 150.0), [0, 0, 255], 2);
    near(page.rgb(96.0, 150.0), [255; 3], 2);
}

const STYLE: &str = "<wps:style><a:lnRef idx=\"2\"><a:srgbClr val=\"0000FF\"/></a:lnRef>\
    <a:fillRef idx=\"3\"><a:srgbClr val=\"00C800\"/></a:fillRef><a:effectRef idx=\"0\"/></wps:style>";
const THEME: &str = "<a:theme xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\"><a:themeElements>\
    <a:fmtScheme><a:fillStyleLst><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill><a:noFill/>\
    <a:gradFill><a:gsLst><a:gs pos=\"0\"><a:srgbClr val=\"000000\"/></a:gs><a:gs pos=\"100000\"><a:schemeClr val=\"phClr\"/>\
    </a:gs></a:gsLst><a:lin ang=\"5400000\"/></a:gradFill></a:fillStyleLst><a:lnStyleLst><a:ln w=\"12700\"/>\
    <a:ln w=\"76200\"><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill></a:ln></a:lnStyleLst></a:fmtScheme>\
    </a:themeElements></a:theme>";

/// The colour that comes out when a drawing asks for one and says how to change it.
fn colored(color: &str) -> [u8; 3] {
    let fill = format!("<a:solidFill>{color}</a:solidFill>");
    look(&shape(&(preset("rect", "") + &fill), "")).rgb(150.0, 150.0)
}

#[test]
fn colours_change_as_in_word() {
    let of = |rgb: &str, how: &str| colored(&format!("<a:srgbClr val=\"{rgb}\">{how}</a:srgbClr>"));
    // The outline of every shape of Word 2007 and of Word 2013, measured in their files.
    near(of("4F81BD", "<a:shade val=\"50000\"/>"), [0x38, 0x5D, 0x8A], 1);
    near(of("4472C4", "<a:shade val=\"50000\"/>"), [0x2F, 0x52, 0x8F], 1);
    // The middle of a theme's blend, measured in a file.
    near(of("4F81BD", "<a:tint val=\"80000\"/><a:satMod val=\"300000\"/>"), [76, 150, 255], 1);
    // A document without a theme has Word's own colours, here three quarters as light.
    near(colored("<a:schemeClr val=\"accent6\"><a:lumMod val=\"75000\"/></a:schemeClr>"), [0x3B, 0x7D, 0x23], 1);
}

const BLACK_LINE: &str = "<w:p><w:pPr><w:shd w:val=\"clear\" w:fill=\"000000\"/><w:spacing w:before=\"0\" w:after=\"0\" \
    w:line=\"300\" w:lineRule=\"exact\"/></w:pPr><w:r><w:t>H</w:t></w:r></w:p>";

/// A shape with eight lines of 15 points in it, each behind black. Only 92.8 points of its height are for text.
fn eight_lines(body: &str) -> String {
    let text = format!("<wps:txbx><w:txbxContent>{}</w:txbxContent></wps:txbx>", BLACK_LINE.repeat(8));
    let line = format!("<a:ln w=\"12700\">{RED}</a:ln>");
    shape(&(preset("rect", "") + &line), &format!("{text}<wps:bodyPr>{body}</wps:bodyPr>"))
}

#[test]
fn text_that_a_box_has_no_room_for_does_not_show() {
    // The seventh line shows in part, as in Word, which cuts at the inset of the box.
    let page = look(&eight_lines("<a:noAutofit/>"));
    let inside = [(110.0, 105.0), (110.0, 190.0), (110.0, 195.0), (110.0, 198.0), (110.0, 210.0)];
    assert_eq!(page.all(&inside), ["black", "black", "black", "white", "white"]);
}

#[test]
fn a_box_can_be_as_high_as_its_text() {
    let page = look(&eight_lines("<a:spAutoFit/>"));
    assert_eq!(page.all(&[(110.0, 198.0), (110.0, 222.0), (110.0, 226.0)]), ["black", "black", "white"]);
    assert_eq!(page.all(&[(150.0, 228.2), (150.0, 200.0)]), ["red", "black"], "the line is around all of the text");
    // It also gets lower. Word leaves the height as it was in the file.
    let low = eight_lines("<a:spAutoFit/>").replace(&BLACK_LINE.repeat(8), &BLACK_LINE.repeat(2));
    assert_eq!(look(&low).all(&[(150.0, 138.2), (150.0, 160.0), (150.0, 200.0)]), ["red", "white", "white"]);
    let older = |style: &str| {
        let line = p("H")
            .replace("<w:p>", "<w:p><w:pPr><w:spacing w:after=\"0\" w:line=\"300\" w:lineRule=\"exact\"/></w:pPr>");
        older(&format!(
            "<v:rect style=\"{AT_100};width:100pt;height:30pt\" strokecolor=\"red\" strokeweight=\"1pt\">\
             <v:textbox style=\"{style}\"><w:txbxContent>{}</w:txbxContent></v:textbox></v:rect>",
            line.repeat(4)
        ))
    };
    assert_eq!(older("mso-fit-shape-to-text:t").all(&[(150.0, 168.2), (150.0, 130.0)]), ["red", "white"]);
    assert_eq!(older("").all(&[(150.0, 168.2), (150.0, 130.0)]), ["white", "red"]);
}

#[test]
fn a_picture_in_a_box_is_cut_at_the_insets() {
    let picture = |id: &str| {
        format!(
            "<w:p><w:r><w:drawing><wp:inline><wp:extent cx=\"2540000\" cy=\"2540000\"/><wp:docPr id=\"2\" name=\"y\"/><a:graphic>\
             <a:graphicData uri=\"u\"><pic:pic><pic:blipFill><a:blip r:embed=\"{id}\"/><a:stretch><a:fillRect/></a:stretch>\
             </pic:blipFill><pic:spPr/></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>"
        )
    };
    let mut s = with_picture(|id| {
        let text = format!("<wps:txbx><w:txbxContent>{}</w:txbxContent></wps:txbx>", picture(id));
        shape(&preset("rect", ""), &format!("{text}<wps:bodyPr><a:noAutofit/></wps:bodyPr>"))
    });
    let page = seen(&mut s);
    // 200 points of red, green, blue and yellow, of which only red fits.
    let places = [(110.0, 120.0), (190.0, 190.0), (195.0, 150.0), (104.0, 150.0), (150.0, 199.0)];
    assert_eq!(page.all(&places), ["red", "red", "white", "white", "white"]);
}

#[test]
fn a_shape_after_a_page_break_is_on_the_next_page() {
    // Measured in Word: the break ends one part of the paragraph, and what hangs from the rest goes with it.
    let at = |emu: u32| {
        shape(&(preset("rect", "") + RED), "").replace(
            "<wp:posOffset>1270000</wp:posOffset></wp:positionV>",
            &format!("<wp:posOffset>{emu}</wp:posOffset></wp:positionV>"),
        )
    };
    let (first, second) = (at(2_540_000), at(1_270_000));
    let s = open(&format!(
        "{}<w:r><w:br w:type=\"page\"/><w:t>after</w:t></w:r>{}",
        first.trim_end_matches("</w:p>"),
        second.trim_start_matches("<w:p>")
    ));
    let tops = |page: usize| -> Vec<f32> {
        let items = s.layout().pages[page].items.iter();
        items.filter_map(|i| if let What::Art { rect, .. } = &i.what { Some(rect.y) } else { None }).collect()
    };
    assert_eq!([tops(0), tops(1)], [vec![200.0], vec![100.0]]);
}

#[test]
fn text_in_a_shape_keeps_clear_of_its_line() {
    // Measured in Word: half of the line is in the shape, and it takes that room even without a colour.
    let left = |line: &str| {
        let body = format!("<wps:txbx><w:txbxContent>{BLACK_LINE}</w:txbxContent></wps:txbx><wps:bodyPr/>");
        let page = look(&shape(&(preset("rect", "") + line), &body));
        let dark = |x: f32| page.at(x, 110.0) == "black";
        (0..60).map(|n| 100.0 + n as f32 / 2.0).find(|x| dark(*x)).unwrap()
    };
    let (none, thick) = (left(""), left(&format!("<a:ln w=\"152400\">{RED}</a:ln>")));
    assert_eq!((none, thick), (107.5, 113.5));
    assert_eq!(left("<a:ln w=\"152400\"><a:noFill/></a:ln>"), thick);
}

#[test]
fn numbers_that_make_no_sense_do_no_harm() {
    let square = |id: &str, how: &str| {
        let fill = format!("<a:blipFill><a:blip r:embed=\"{id}\"/>{how}</a:blipFill>");
        shape(&(preset("rect", "") + &fill), "")
    };
    let old = |id: &str, more: &str| {
        format!(
            "<w:p><w:r><w:pict><v:shape style=\"{AT_100};width:100pt;height:100pt\"><v:imagedata r:id=\"{id}\" {more}/>\
             </v:shape></w:pict></w:r></w:p>"
        )
    };
    let quarters = [(125.0, 125.0), (175.0, 125.0), (125.0, 175.0), (175.0, 175.0)];
    for bad in ["nan", "inf", "-inf", "1e39", "-1e30"] {
        let crop = format!("<a:srcRect l=\"{bad}\" t=\"{bad}\"/><a:stretch><a:fillRect/></a:stretch>");
        let fill = format!("<a:stretch><a:fillRect l=\"{bad}\" b=\"{bad}\"/></a:stretch>");
        for mut s in [
            with_picture(|id| square(id, &crop)),
            with_picture(|id| square(id, &fill)),
            with_picture(|id| old(id, &format!("croptop=\"{bad}\" cropright=\"{bad}\""))),
        ] {
            assert_eq!(seen(&mut s).all(&quarters), ["red", "green", "blue", "yellow"], "{bad}");
        }
    }
}

/// `n` words of one letter, on black as far as the lines reach.
fn words_on_black(n: usize) -> String {
    BLACK_LINE.replace("<w:t>H</w:t>", &format!("<w:t>{}</w:t>", vec!["H"; n].join(" ")))
}

#[test]
fn text_that_does_not_wrap_stays_on_one_line() {
    // Measured in Word: scraped vaccines_history_chapter, where such a box is as wide as its longest line.
    let page = |fit: &str| {
        let text = format!("<wps:txbx><w:txbxContent>{}</w:txbxContent></wps:txbx>", words_on_black(20));
        let line = format!("<a:ln w=\"12700\">{RED}</a:ln>");
        let body = format!("{text}<wps:bodyPr wrap=\"none\">{fit}</wps:bodyPr>");
        look(&shape(&(preset("rect", "") + &line), &body))
    };
    let places = [(290.0, 106.0), (150.0, 118.0), (150.0, 121.0), (314.0, 110.0)];
    let one = page("<a:spAutoFit/>");
    assert_eq!(one.all(&places), ["black", "black", "white", "white"]);
    // 20 words of 7.22 points and 19 spaces of 2.78 take 197.3, the insets 14.4 and the line 1.
    assert_eq!(one.at(312.7, 110.0), "red");
    let loose = page("<a:noAutofit/>");
    assert_eq!(loose.all(&places), ["black", "black", "white", "white"]);
    assert_eq!(loose.at(200.0, 150.0), "red", "the shape itself stays as it is");
    let old = older(&format!(
        "<v:rect style=\"{AT_100};width:100pt;height:100pt;mso-wrap-style:none\" strokecolor=\"red\" strokeweight=\"1pt\">\
         <v:textbox style=\"mso-fit-shape-to-text:t\"><w:txbxContent>{}</w:txbxContent></v:textbox></v:rect>",
        words_on_black(20)
    ));
    assert_eq!(old.all(&places), ["black", "black", "white", "white"]);
}

#[test]
fn a_box_that_does_not_wrap_is_centred_by_its_own_width() {
    // Measured in Word: the page numbers of scraped chinese_costume_design_course.
    let text = format!("<wps:txbx><w:txbxContent>{BLACK_LINE}</w:txbxContent></wps:txbx>");
    let body = shape(&preset("rect", ""), &format!("{text}<wps:bodyPr wrap=\"none\"><a:spAutoFit/></wps:bodyPr>"));
    let middle = body.replacen("<wp:posOffset>1270000</wp:posOffset>", "<wp:align>center</wp:align>", 1);
    let [left, _, right, _] = look(&middle).extent();
    assert!(((left + right) / 2.0 - 297.6).abs() < 1.0, "{left} {right}");
    assert!(right - left < 9.0, "{left} {right}");
}

#[test]
fn a_box_in_the_text_is_as_high_as_its_own_text() {
    let after = |lines: usize| {
        let text = format!("<wps:txbx><w:txbxContent>{}</w:txbxContent></wps:txbx>", BLACK_LINE.repeat(lines));
        let held = shape(&preset("rect", ""), &format!("{text}<wps:bodyPr><a:spAutoFit/></wps:bodyPr>"));
        let (start, rest) = held.split_once("<wp:anchor ").unwrap();
        let (_, rest) = rest.split_once("<wp:extent ").unwrap();
        let held = format!("{start}<wp:inline><wp:extent {}", rest.replace("<wp:wrapNone/>", ""));
        let s = open(&format!("{}{}", held.replace("wp:anchor", "wp:inline"), p("after")));
        let items = &s.layout().pages[0].items;
        let high = items.iter().find_map(|i| if let What::Art { rect, .. } = &i.what { Some(rect.h) } else { None });
        let next = items.iter().rev().find_map(|i| if let What::Text { y, .. } = &i.what { Some(*y) } else { None });
        (high.unwrap(), next.unwrap())
    };
    let ((low, below), (high, further)) = (after(2), after(8));
    assert_eq!((low.round(), high.round()), (37.0, 127.0), "2 and 8 lines of 15 points, and 7.2 for the insets");
    assert!((further - below - 90.0).abs() < 0.1, "{below} {further}");
}

#[test]
fn an_older_line_goes_through_its_points() {
    // As in superdoc 12-12-vml-shapes-images: the points are told from where the shape hangs, in no box of their own.
    let page = older(
        "<v:polyline style=\"position:absolute;mso-position-horizontal-relative:page;mso-position-vertical-relative:page\" \
         points=\"100pt,140pt,140pt,100pt,180pt,140pt\" filled=\"f\" strokecolor=\"red\" strokeweight=\"3pt\"/>",
    );
    let places = [(120.0, 120.0), (160.0, 120.0), (140.0, 130.0), (140.0, 101.5)];
    assert_eq!(page.all(&places), ["red", "red", "white", "red"]);
}

#[test]
fn colours_have_many_names() {
    let named = |name: &str| look(&shape(&(preset("rect", "") + &format!("<a:solidFill>{name}</a:solidFill>")), ""));
    let at = |page: Seen| page.rgb(150.0, 150.0);
    // ECMA-376, ST_PresetColorVal.
    for (name, rgb) in [
        ("lightBlue", [173, 216, 230]),
        ("ltBlue", [173, 216, 230]),
        ("dkSlateGray", [47, 79, 79]),
        ("medSeaGreen", [60, 179, 113]),
        ("yellowGreen", [154, 205, 50]),
        ("black", [0, 0, 0]),
    ] {
        near(at(named(&format!("<a:prstClr val=\"{name}\"/>"))), rgb, 1);
    }
    near(at(named("<a:hslClr hue=\"7200000\" sat=\"100000\" lum=\"50000\"/>")), [0, 255, 0], 1);
    // Told as light: 21.6 percent of it is the middle of what a screen is told.
    near(at(named("<a:scrgbClr r=\"100000\" g=\"21586\" b=\"0\"/>")), [255, 128, 0], 1);
    near(
        at(named("<a:srgbClr val=\"FF0000\"><a:alpha val=\"50000\"/><a:alphaMod val=\"50000\"/></a:srgbClr>")),
        [255, 191, 191],
        2,
    );
    let old = |color: &str| {
        let style = format!("{AT_100};width:100pt;height:100pt");
        at(older(&format!("<v:rect style=\"{style}\" fillcolor=\"{color}\" stroked=\"f\"/>")))
    };
    near(old("rgb(0, 128,255)"), [0, 128, 255], 0);
    near(old("cornflowerblue [3204]"), [100, 149, 237], 0);
    near(old("buttonFace"), [240, 240, 240], 0);
}

#[test]
fn a_fill_of_an_older_shape_can_have_its_own_colour() {
    let style = format!("{AT_100};width:100pt;height:100pt");
    let page = older(&format!("<v:rect style=\"{style}\" stroked=\"f\"><v:fill color=\"red\"/></v:rect>"));
    assert_eq!(page.at(150.0, 150.0), "red");
}

#[test]
fn a_picture_can_be_grey_two_colours_or_see_through() {
    let with = |change: &str| {
        let mut s = with_picture(|id| {
            let fill = format!("<a:blipFill><a:blip r:embed=\"{id}\">{change}</a:blip><a:stretch/></a:blipFill>");
            shape(&(preset("rect", "") + &fill), "")
        });
        let page = seen(&mut s);
        [(125.0, 125.0), (175.0, 125.0), (125.0, 175.0), (175.0, 175.0)].map(|(x, y)| page.rgb(x, y))
    };
    // How bright red, green, blue and yellow are for Word, measured in cases picture-part-reuse (GB-04).
    let bright: [u8; 4] = [54, 182, 18, 237];
    for (have, want) in with("<a:grayscl/>").into_iter().zip(bright) {
        near(have, [want; 3], 3);
    }
    let two = "<a:biLevel thresh=\"50000\"/>";
    assert_eq!(with(two), [[0; 3], [255; 3], [0; 3], [255; 3]]);
    let blue = "<a:duotone><a:srgbClr val=\"000000\"/><a:srgbClr val=\"0000FF\"/></a:duotone>";
    for (have, want) in with(blue).into_iter().zip(bright) {
        near(have, [0, 0, want], 3);
    }
    near(with("<a:alphaModFix amt=\"40000\"/>")[0], [255, 153, 153], 2);
    // Without an amount all of it shows.
    near(with("<a:alphaModFix/>")[0], [255, 0, 0], 1);
}

#[test]
fn a_line_can_be_seen_through_and_have_gaps() {
    let line = |more: &str| {
        let red = "<a:solidFill><a:srgbClr val=\"FF0000\"><a:alpha val=\"50000\"/></a:srgbClr></a:solidFill>";
        look(&shape(&format!("{}<a:ln w=\"127000\">{red}{more}</a:ln>", preset("rect", "")), ""))
    };
    near(line("").rgb(150.0, 100.0), [255, 128, 128], 2);
    for style in [
        "<a:prstDash val=\"lgDashDotDot\"/>",
        "<a:prstDash val=\"sysDashDotDot\"/>",
        "<a:custDash><a:ds d=\"300000\" sp=\"100000\"/></a:custDash>",
    ] {
        let page = line(style);
        assert!((100..200).any(|x| page.at(x as f32, 100.0) == "white"), "{style}");
    }
}

#[test]
fn the_theme_has_fills_for_shapes_and_for_backgrounds() {
    // ECMA-376, 20.1.4.2.10: 0 and 1000 are no fill, 1001 is the first of those for backgrounds.
    let page = |number: u32| {
        let style = format!(
            "<wps:style><a:lnRef idx=\"0\"><a:srgbClr val=\"0000FF\"/></a:lnRef><a:fillRef idx=\"{number}\">\
             <a:srgbClr val=\"FF0000\"/></a:fillRef><a:effectRef idx=\"0\"/><a:fontRef idx=\"minor\"/></wps:style>"
        );
        look(&shape(&preset("rect", ""), &style)).at(150.0, 150.0)
    };
    assert_eq!([0, 1, 1000, 1001].map(page), ["white", "red", "white", "red"]);
}

#[test]
fn a_group_is_turned_as_a_whole() {
    let member = |x: u32, w: u32, h: u32| {
        format!(
            "<wps:wsp><wps:spPr><a:xfrm><a:off x=\"{x}\" y=\"0\"/><a:ext cx=\"{w}\" cy=\"{h}\"/></a:xfrm>{}{RED}</wps:spPr>\
             <wps:bodyPr/></wps:wsp>",
            preset("rect", "")
        )
    };
    let group = |how: &str| {
        let all = "<a:off x=\"0\" y=\"0\"/><a:ext cx=\"1270000\" cy=\"1270000\"/><a:chOff x=\"0\" y=\"0\"/>\
             <a:chExt cx=\"1270000\" cy=\"1270000\"/>";
        // A bar of 40 by 20 points in the upper left corner.
        let one = shape("", "").replace(
            "<wps:wsp><wps:spPr></wps:spPr></wps:wsp>",
            &format!(
                "<wpg:wgp><wpg:cNvGrpSpPr/><wpg:grpSpPr><a:xfrm {how}>{all}</a:xfrm></wpg:grpSpPr>{}</wpg:wgp>",
                member(0, 508_000, 254_000)
            ),
        );
        look(&one).extent().map(f32::round)
    };
    assert_eq!(group(""), [100.0, 100.0, 140.0, 120.0]);
    assert_eq!(group("flipH=\"1\""), [160.0, 100.0, 200.0, 120.0]);
    // A quarter to the right brings it to the upper right corner, standing.
    assert_eq!(group("rot=\"5400000\""), [180.0, 100.0, 200.0, 140.0]);
    let old = |how: &str| {
        older(&format!(
            "<v:group style=\"{AT_100};width:100pt;height:100pt;{how}\" coordsize=\"100,100\"><v:rect \
             style=\"position:absolute;left:0;top:0;width:40;height:20\" fillcolor=\"red\" stroked=\"f\"/></v:group>"
        ))
        .extent()
        .map(f32::round)
    };
    assert_eq!(old("rotation:90"), [180.0, 100.0, 200.0, 140.0]);
    assert_eq!(old("flip:y"), [100.0, 180.0, 140.0, 200.0]);
}

#[test]
fn an_older_shape_moves_the_points_that_it_says() {
    // The arrow to the right as Word writes it, once with a longer and thinner head.
    let arrow = |adj: &str| {
        older(&format!(
            "<v:shapetype id=\"_x0000_t13\" coordsize=\"21600,21600\" o:spt=\"13\" adj=\"16200,5400\" \
             path=\"m@0,l@0@1,0@1,0@2@0@2@0,21600,21600,10800xe\"><v:formulas><v:f eqn=\"val #0\"/><v:f eqn=\"val #1\"/>\
             <v:f eqn=\"sum height 0 #1\"/><v:f eqn=\"sum 10800 0 #1\"/></v:formulas></v:shapetype>\
             <v:shape type=\"#_x0000_t13\" style=\"{AT_100};width:100pt;height:100pt\" {adj} fillcolor=\"red\" stroked=\"f\"/>"
        ))
        .all(&[(110.0, 130.0), (110.0, 145.0), (60.0 + 65.0, 140.0), (160.0, 120.0)])
    };
    assert_eq!(arrow(""), ["red", "red", "red", "white"]);
    assert_eq!(arrow("adj=\"10800,9000\""), ["white", "red", "white", "red"]);
}

#[test]
fn an_older_path_can_leave_out_what_a_minus_shows() {
    let page = older(&format!(
        "<v:shape style=\"{AT_100};width:100pt;height:100pt\" coordorigin=\"-50,-50\" coordsize=\"100,100\" \
         path=\"m-50-50l0-50,0,0-50,0xe\" fillcolor=\"red\" stroked=\"f\"/>"
    ));
    assert_eq!(page.extent().map(f32::round), [100.0, 100.0, 150.0, 150.0]);
}

#[test]
fn a_shape_without_an_outline_shows_nothing() {
    let none = format!("<a:custGeom><a:avLst/><a:pathLst/></a:custGeom>{RED}");
    assert_eq!(look(&shape(&none, "")).at(150.0, 150.0), "white");
}

#[test]
fn a_picture_that_fills_a_group_goes_on_from_one_member_to_the_next() {
    let member = |x: u32, y: u32| {
        format!(
            "<wps:wsp><wps:spPr><a:xfrm><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"635000\" cy=\"635000\"/></a:xfrm>{}\
             <a:grpFill/></wps:spPr><wps:bodyPr/></wps:wsp>",
            preset("rect", "")
        )
    };
    let mut s = with_picture(|id| {
        shape("", "").replace("<wps:wsp><wps:spPr></wps:spPr></wps:wsp>", &format!(
            "<wpg:wgp><wpg:cNvGrpSpPr/><wpg:grpSpPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"1270000\" cy=\"1270000\"/>\
             <a:chOff x=\"0\" y=\"0\"/><a:chExt cx=\"1270000\" cy=\"1270000\"/></a:xfrm><a:blipFill><a:blip r:embed=\"{id}\"/>\
             <a:stretch><a:fillRect/></a:stretch></a:blipFill></wpg:grpSpPr>{}{}</wpg:wgp>",
            member(0, 0),
            member(635_000, 635_000)
        ))
    });
    let quarters = [(125.0, 125.0), (175.0, 125.0), (125.0, 175.0), (175.0, 175.0)];
    assert_eq!(seen(&mut s).all(&quarters), ["red", "white", "white", "yellow"]);
}

#[test]
fn text_that_runs_down_shows_in_full() {
    let page = look(&eight_lines("<a:noAutofit/>").replace("<wps:bodyPr>", "<wps:bodyPr vert=\"vert270\">"));
    assert_eq!(page.at(150.0, 210.0), "black", "Write sets it across, where it may need more room");
}

#[test]
fn older_pictures_and_fills_have_looks_of_their_own() {
    let square = format!("{AT_100};width:100pt;height:100pt");
    let picture = |how: &str| {
        let mut s = with_picture(|id| {
            format!(
                "<w:p><w:r><w:pict><v:shape style=\"{square}\"><v:imagedata r:id=\"{id}\" {how}/></v:shape></w:pict></w:r></w:p>"
            )
        });
        seen(&mut s).rgb(125.0, 125.0)
    };
    near(picture("grayscale=\"t\""), [54; 3], 3);
    assert_eq!(picture("grayscale=\"t\" bilevel=\"t\""), [0; 3]);
    let fill = |kind: &str| {
        let mut s = with_picture(|id| {
            format!(
                "<w:p><w:r><w:pict><v:rect style=\"{square}\" stroked=\"f\"><v:fill r:id=\"{id}\" type=\"{kind}\"/></v:rect>\
                 </w:pict></w:r></w:p>"
            )
        });
        seen(&mut s).all(&[(110.0, 110.0), (145.0, 110.0), (190.0, 110.0)])
    };
    assert_eq!(fill("frame"), ["red", "red", "green"]);
    assert_eq!(fill("tile"), ["red", "green", "red"], "the picture is 72 points wide");
    let round = older(&format!(
        "<v:rect style=\"{square}\" fillcolor=\"black\" stroked=\"f\"><v:fill type=\"gradientRadial\" color2=\"red\" \
         focus=\"100%\" focusposition=\".5,.5\"/></v:rect>"
    ));
    let (middle, edge) = (round.rgb(150.0, 150.0)[0], round.rgb(101.0, 150.0)[0]);
    assert!(middle.abs_diff(edge) > 200, "{middle} {edge}");
    let line = |style: &str| {
        let page = older(&format!(
            "<v:rect style=\"{square}\" filled=\"f\" strokecolor=\"red\" strokeweight=\"4pt\"><v:stroke dashstyle=\"{style}\"/></v:rect>"
        ));
        (105..195).any(|x| page.at(x as f32, 100.0) == "white")
    };
    assert_eq!(["solid", "dash", "1 1", "longDashDotDot"].map(line), [false, true, true, true]);
}
