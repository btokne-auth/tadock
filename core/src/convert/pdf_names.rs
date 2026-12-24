//! What letters are called inside PDF files, and how wide the letters of the oldest fonts are.

/// Pairs: the name of a letter, and the letter. Single letters are called what they are.
const NAMES: &str = "\
AE Æ Aacute Á Abreve Ă Acircumflex Â Adieresis Ä Agrave À Alpha Α Amacron Ā Aogonek Ą Aring Å Atilde \
Ã Beta Β Cacute Ć Ccaron Č Ccedilla Ç Ccircumflex Ĉ Cdot Ċ Cdotaccent Ċ Chi Χ Dcaron Ď Dcroat Đ \
Delta Δ Dslash Đ Eacute É Ebreve Ĕ Ecaron Ě Ecircumflex Ê Edieresis Ë Edot Ė Edotaccent Ė Egrave È \
Emacron Ē Eng Ŋ Eogonek Ę Epsilon Ε Eta Η Eth Ð Euro € Gamma Γ Gbreve Ğ Gcedilla Ģ Gcircumflex Ĝ \
Gcommaaccent Ģ Gdot Ġ Gdotaccent Ġ Hbar Ħ Hcircumflex Ĥ IJ Ĳ Iacute Í Ibreve Ĭ Icircumflex Î \
Idieresis Ï Idot İ Idotaccent İ Igrave Ì Imacron Ī Iogonek Į Iota Ι Iotadieresis Ϊ Itilde Ĩ \
Jcircumflex Ĵ Kappa Κ Kcedilla Ķ Kcommaaccent Ķ Lacute Ĺ Lambda Λ Lcaron Ľ Lcedilla Ļ Lcommaaccent Ļ \
Ldot Ŀ Ldotaccent Ŀ Lslash Ł Mu Μ Nacute Ń Ncaron Ň Ncedilla Ņ Ncommaaccent Ņ Ntilde Ñ Nu Ν OE Œ \
Oacute Ó Obreve Ŏ Ocircumflex Ô Odblacute Ő Odieresis Ö Ograve Ò Ohm Ω Ohungarumlaut Ő Omacron Ō \
Omega Ω Omicron Ο Oslash Ø Otilde Õ Phi Φ Pi Π Psi Ψ Racute Ŕ Rcaron Ř Rcedilla Ŗ Rcommaaccent Ŗ Rho \
Ρ Sacute Ś Scaron Š Scedilla Ş Scircumflex Ŝ Scommaaccent Ș Sigma Σ Tau Τ Tbar Ŧ Tcaron Ť Tcedilla Ţ \
Tcommaaccent Ţ Theta Θ Thorn Þ Uacute Ú Ubreve Ŭ Ucircumflex Û Udblacute Ű Udieresis Ü Ugrave Ù \
Uhungarumlaut Ű Umacron Ū Uogonek Ų Upsilon Υ Upsilon1 ϒ Upsilondieresis Ϋ Upsilonhooksymbol ϒ Uring \
Ů Utilde Ũ Wcircumflex Ŵ Xi Ξ Yacute Ý Ycircumflex Ŷ Ydieresis Ÿ Zacute Ź Zcaron Ž Zdot Ż Zdotaccent \
Ż Zeta Ζ a19 ✓ a20 ✔ aacute á abreve ă acircumflex â acute ´ adieresis ä ae æ agrave à alpha α \
alphatonos ά amacron ā ampersand & angbracketleft ⟨ angbracketright ⟩ angle ∠ aogonek ą approxequal \
≈ approximatelyequal ≅ aring å arrowboth ↔ arrowdblboth ⇔ arrowdblleft ⇐ arrowdblright ⇒ arrowdown ↓ \
arrowleft ← arrowleftdbl ⇐ arrowright → arrowup ↑ asciicircum ^ asciitilde ~ asterisk * asteriskmath \
* asterism ⁂ at @ atilde ã backslash \\ bar | beta β blackcircle ● blacksmallsquare ▪ blacksquare ■ \
braceleft { braceright } bracketleft [ bracketright ] breve ˘ brokenbar ¦ bullet • bulletoperator ∙ \
cacute ć caron ˇ ccaron č ccedilla ç ccircumflex ĉ cdot ċ cdotaccent ċ cedilla ¸ cent ¢ check ✓ \
checkmark ✓ chi χ circle ○ circlecopyrt © circlemultiply ⊗ circleplus ⊕ circumflex ˆ colon : comma , \
congruent ≅ controlDEL  copyright © currency ¤ dagger † daggerdbl ‡ dblarrowleft ⇔ dblarrowright ⇒ \
dbllowline ‗ dblverticalbar ‖ dcaron ď dcroat đ degree ° delta δ dieresis ¨ divide ÷ divisionslash ∕ \
dmacron đ dollar $ dotaccent ˙ dotlessi ı dotlessj ȷ dotmath ⋅ eacute é ebreve ĕ ecaron ě \
ecircumflex ê edieresis ë edot ė edotaccent ė egrave è eight 8 element ∈ ellipsis … emacron ē emdash \
— emptyset ∅ endash – eng ŋ eogonek ę epsilon ε epsilontonos έ equal = equivalence ≡ eta η etatonos \
ή eth ð euro € exclam ! exclamdbl ‼ exclamdown ¡ existential ∃ ff ff ffi ffi ffl ffl fi fi \
figuredash ‒ filledbox ■ five 5 fl fl florin ƒ forall ∀ four 4 fraction ⁄ gamma γ gbreve ğ gcedilla \
ģ gcircumflex ĝ gcommaaccent ģ gdot ġ gdotaccent ġ germandbls ß gradient ∇ grave ` greater > \
greaterequal ≥ guillemotleft « guillemotright » guilsinglleft ‹ guilsinglright › hbar ħ hcircumflex \
ĥ horizontalbar ― hungarumlaut ˝ hyphen - hyphentwo ‐ iacute í ibreve ĭ icircumflex î idieresis ï \
igrave ì ij ĳ ilde ˜ imacron ī increment ∆ infinity ∞ integral ∫ intersection ∩ iogonek į iota ι \
iotadieresis ϊ iotatonos ί itilde ĩ jcircumflex ĵ kappa κ kcedilla ķ kcommaaccent ķ kgreenlandic ĸ \
lacute ĺ lambda λ lcaron ľ lcedilla ļ lcommaaccent ļ ldot ŀ ldotaccent ŀ less < lessequal ≤ \
logicaland ∧ logicalnot ¬ logicalor ∨ longs ſ lozenge ◊ lslash ł macron ¯ minus − minute ′ mu µ mu1 \
µ multiply × nabla ∇ nacute ń napostrophe ŉ ncaron ň ncedilla ņ ncommaaccent ņ nine 9 notelement ∉ \
notelementof ∉ notequal ≠ ntilde ñ nu ν numbersign # oacute ó obreve ŏ ocircumflex ô odblacute ő \
odieresis ö oe œ ogonek ˛ ograve ò ohungarumlaut ő omacron ō omega ω omega1 ϖ omegatonos ώ omicron ο \
omicrontonos ό one 1 onedotenleader ․ onehalf ½ onequarter ¼ onesuperior ¹ openbullet ◦ ordfeminine \
ª ordmasculine º oslash ø otilde õ overline ‾ paragraph ¶ parenleft ( parenright ) partialdiff ∂ \
percent % period . periodcentered · perpendicular ⊥ perthousand ‰ phi φ phi1 ϕ pi π plus + \
pluscircle ⊕ plusminus ± primereversed ‵ product ∏ propersubset ⊂ propersuperset ⊃ proportional ∝ \
psi ψ question ? questiondown ¿ quotedbl \" quotedblbase „ quotedblleft “ quotedblright ” quoteleft ‘ \
quoteleftreversed ‛ quotereversed ‛ quoteright ’ quoterightn ŉ quotesinglbase ‚ quotesingle ' racute \
ŕ radical √ rcaron ř rcedilla ŗ rcommaaccent ŗ referencemark ※ reflexsubset ⊆ reflexsuperset ⊇ \
registered ® rho ρ ring ˚ sacute ś scaron š scedilla ş scircumflex ŝ scommaaccent ș second ″ section \
§ semicolon ; seven 7 sfthyphen - sigma σ sigma1 ς sigmafinal ς similar ∼ six 6 slash / slong ſ \
softhyphen - sterling £ subset ⊂ subsetorequal ⊆ suchthat ∋ summation ∑ superset ⊃ supersetorequal ⊇ \
tau τ tbar ŧ tcaron ť tcedilla ţ tcommaaccent ţ thereexists ∃ therefore ∴ theta θ theta1 ϑ thorn þ \
three 3 threequarters ¾ threesuperior ³ tilde ˜ tildeoperator ∼ timescircle ⊗ trademark ™ two 2 \
twodotenleader ‥ twodotleader ‥ twosuperior ² uacute ú ubreve ŭ ucircumflex û udblacute ű udieresis \
ü ugrave ù uhungarumlaut ű umacron ū underscore _ underscoredbl ‗ union ∪ universal ∀ uogonek ų \
upsilon υ upsilondieresis ϋ upsilondieresistonos ΰ upsilontonos ύ uring ů utilde ũ verticalbar | \
wcircumflex ŵ whitebullet ◦ whitecircle ○ whitesmallsquare ▫ whitesquare □ xi ξ yacute ý ycircumflex \
ŷ ydieresis ÿ yen ¥ zacute ź zcaron ž zdot ż zdotaccent ż zero 0 zeta ζ";

/// The letters from 0x20 on, in the three ways that old fonts count them. A "\0" is not a letter.
pub const STANDARD: &str = " !\"#$%&’()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_‘abcdefghijklmnopqrstuvwxyz{|}~\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0¡¢£⁄¥ƒ§¤'“«‹›ﬁﬂ\0–†‡·\0¶•‚„”»…‰\0¿\0`´ˆ˜¯˘˙¨\0˚¸\0˝˛ˇ—\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0Æ\0ª\0\0\0\0ŁØŒº\0\0\0\0\0æ\0\0\0ı\0\0łøœß\0\0\0\0";
pub const SYMBOL: &str = " !∀#∃%&∋()*+,−./0123456789:;<=>?≅ΑΒΧΔΕΦΓΗΙϑΚΛΜΝΟΠΘΡΣΤΥςΩΞΨΖ[∴]⊥_\0αβχδεφγηιϕκλµνοπθρστυϖωξψζ{|}∼\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0€ϒ′≤⁄∞ƒ\0\0\0\0↔←↑→↓°±″≥×∝∂•÷≠≡≈…\0\0\0\0\0\0\0⊗⊕∅∩∪⊃⊇\0⊂⊆∈∉∠∇\0\0\0∏√⋅¬∧∨⇔⇐\0⇒\0◊\0\0\0\0∑\0\0\0\0\0\0\0\0\0\0\0\0∫\0\0\0\0\0\0\0\0\0\0\0\0\0";
/// The same for old Macs, from 0x80 on.
pub const MAC: &str = "ÄÅÇÉÑÖÜáàâäãåçéèêëíìîïñóòôöõúùûü†°¢£§•¶ß®©™´¨≠ÆØ∞±≤≥¥µ∂∑∏π∫ªºΩæø¿¡¬√ƒ≈∆«»… ÀÃÕŒœ–—“”‘’÷◊ÿŸ⁄€‹›ﬁﬂ‡·‚„‰ÂÊÁËÈÍÎÏÌÓÔÒÚÛÙıˆ˜¯˘˙˚¸˝˛ˇ";

/// From the space to "~".
pub const HELVETICA: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 222, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556, 556,
    556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667, 611, 778, 722, 278,
    500, 667, 556, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 278, 278, 278, 469,
    556, 222, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556, 556, 556, 333, 500,
    278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];
pub const HELVETICA_BOLD: [u16; 95] = [
    278, 333, 474, 556, 556, 889, 722, 278, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556, 556,
    556, 556, 556, 556, 556, 333, 333, 584, 584, 584, 611, 975, 722, 722, 722, 722, 667, 611, 778, 722, 278,
    556, 722, 611, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 333, 278, 333, 584,
    556, 278, 556, 611, 556, 611, 556, 333, 611, 611, 278, 278, 556, 278, 889, 611, 611, 611, 611, 389, 556,
    333, 611, 556, 778, 556, 556, 500, 389, 280, 389, 584,
];
pub const TIMES: [u16; 95] = [
    250, 333, 408, 500, 500, 833, 778, 333, 333, 333, 500, 564, 250, 333, 250, 278, 500, 500, 500, 500, 500,
    500, 500, 500, 500, 500, 278, 278, 564, 564, 564, 444, 921, 722, 667, 667, 722, 611, 556, 722, 722, 333,
    389, 722, 611, 889, 722, 722, 556, 722, 667, 556, 611, 722, 722, 944, 722, 722, 611, 333, 278, 333, 469,
    500, 333, 444, 500, 444, 500, 444, 333, 500, 500, 278, 278, 500, 278, 778, 500, 500, 500, 500, 333, 389,
    278, 500, 500, 722, 500, 500, 444, 480, 200, 480, 541,
];
pub const TIMES_BOLD: [u16; 95] = [
    250, 333, 555, 500, 500, 1000, 833, 333, 333, 333, 500, 570, 250, 333, 250, 278, 500, 500, 500, 500, 500,
    500, 500, 500, 500, 500, 333, 333, 570, 570, 570, 500, 930, 722, 667, 722, 722, 667, 611, 778, 778, 389,
    500, 778, 667, 944, 722, 778, 611, 778, 722, 556, 667, 722, 722, 1000, 722, 722, 667, 333, 278, 333, 581,
    500, 333, 500, 556, 444, 556, 444, 333, 500, 556, 278, 333, 556, 278, 833, 556, 500, 556, 556, 444, 389,
    333, 556, 500, 722, 500, 500, 444, 394, 220, 394, 520,
];

/// The letter for a name like "ntilde", "uni20B1" or "f_i".
pub fn letter(name: &str) -> Option<String> {
    let name = name.split('.').next().filter(|n| !n.is_empty())?;
    if name.contains('_') {
        return name.split('_').map(letter).collect();
    }
    if name.chars().count() == 1 {
        return Some(name.into());
    }
    if matches!(name, "space" | "nbspace" | "nonbreakingspace" | "visiblespace") {
        return Some(" ".into());
    }
    let code = |digits: &str| char::from_u32(u32::from_str_radix(digits, 16).ok()?).map(String::from);
    if let Some(digits) = name.strip_prefix("uni")
        && digits.len() >= 4
        && digits.is_ascii()
    {
        return digits.as_bytes().chunks_exact(4).map(|d| code(std::str::from_utf8(d).ok()?)).collect();
    }
    if let Some(digits) = name.strip_prefix('u').filter(|d| (4..=6).contains(&d.len()))
        && let Some(found) = code(digits)
    {
        return Some(found);
    }
    let mut all = NAMES.split(' ');
    while let (Some(one), Some(letter)) = (all.next(), all.next()) {
        if one == name {
            return Some(letter.into());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        for (name, wanted) in [
            ("ntilde", "ñ"),
            ("A", "A"),
            ("uni20B1", "₱"),
            ("u1F600", "😀"),
            ("f_i", "fi"),
            ("ffi", "ffi"),
            ("a.alt", "a"),
            ("space", " "),
            ("quotedbl", "\""),
            ("backslash", "\\"),
            ("bullet", "•"),
            ("uni00660069", "fi"),
        ] {
            assert_eq!(letter(name).as_deref(), Some(wanted), "{name}");
        }
        assert_eq!(letter("g123"), None);
        assert_eq!((STANDARD.chars().count(), SYMBOL.chars().count(), MAC.chars().count()), (224, 224, 128));
        assert_eq!(STANDARD.chars().nth(0xAE - 0x20), Some('\u{FB01}'));
    }
}
