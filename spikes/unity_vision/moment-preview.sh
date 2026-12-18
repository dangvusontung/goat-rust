#!/bin/bash
# Encode the Editor walkthroughs from their actual match clocks and results.
set -eu
cd "$(dirname "$0")"
preview=MomentPreview
frames=Build/MomentFrames
movie=Build/GOAT-Moments-M1.mp4
hint=
if [[ "${1:-}" == --live-tap ]]; then
    shift
    preview=LiveTapPreview
    frames=Build/LiveTapFrames
    movie=Build/GOAT-M2a.mp4
    hint='drawbox=393:578:494:42:0x062D31@0.94:t=fill,'
fi
if [[ "${1:-}" != --encode-only ]]; then
    GOAT_MOMENT_VIDEO=1 bash run.sh "$preview"
fi
subtitles=$frames/scoreboard.ass
cat > "$subtitles" <<'ASS'
[Script Info]
ScriptType: v4.00+
PlayResX: 1280
PlayResY: 640
ScaledBorderAndShadow: yes
[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
Style: Score,Barlow,27,&H00CAF1FF,&H00000000,&H00312D06,&H00312D06,-1,0,0,0,100,100,0,0,1,0,0,5,0,0,0,1
[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
ASS
awk -F '\t' -v preview="$preview" '
function timecode(f,k) {
    k=int(f*100/30+.5)
    return sprintf("0:00:%02d.%02d",int(k/100),k%100)
}
function line(x,y,txt) {
    printf "Dialogue: 1,%s,%s,Score,,0,0,0,,{\\pos(%d,%d)}%s\n",start,stop,x,y,txt
}
function writebar(f) {
    start=timecode(first);stop=timecode(f)
    line(73,43,sprintf("{\\c&H312D06&}%02d:%02d",int(clock/60),clock%60))
    line(164,43,"{\\c&HCEE94F&}LAM")
    line(244,43,score)
    line(321,43,"{\\c&H7D8EFF&}ĐỎ")
    line(1117,43,"{\\fs23\\c&H51D4FF&}"label)
    if(hint!="")line(640,599,"{\\fs24}"hint)
}
{
    key=$2 FS $3 FS $4 FS $5 FS $6
    if(key!=prev) {
        if(NR>1)writebar($1)
        first=$1;prev=key;clock=$3;score=$4"  –  "$5
        label=($7=="Watch" || $6=="GOAL!")?($2==2?"GIAO HỮU    /    HIỆP 1":"GIAO HỮU    /    HIỆP 2"):$6
        if(preview=="LiveTapPreview"){
            label=$2
            hint=($2=="PRESSING"?"Chạm đối thủ đang giữ bóng để áp sát":$2=="PHẢN CÔNG"?"Chạm vào khoảng trống khi vừa đoạt bóng":"Chạm khoảng trống để số 10 chạy chỗ")
        }
    }
}
END {writebar(NR)}
' "$frames/timeline.tsv" >> "$subtitles"
mkdir -p "$frames/fonts"
cp Assets/Resources/Barlow-Bold.ttf "$frames/fonts/"
count=$(wc -l < "$frames/timeline.tsv")
ffmpeg -y -loglevel error -framerate 30 -i "$frames/%05d.jpg" -frames:v "$count" \
    -vf "drawbox=24:22:336:42:0x062D31:t=fill,drawbox=24:22:98:42:0xFFD451:t=fill,drawbox=978:22:278:42:0x062D31:t=fill,drawbox=978:22:5:42:0xF65338:t=fill,${hint}ass=$subtitles:fontsdir=$frames/fonts,format=yuv420p" \
    -an -c:v libx264 -preset fast -crf 16 -movflags +faststart "$movie"

if [[ "$preview" == LiveTapPreview ]]; then
    # Match the two frame numbers, then enlarge the same midfield region.
    # The first run is identical. Only the pressing touch differs.
    sed '/^Dialogue:/,$d' "$subtitles" > "$frames/compare.ass"
    cat >> "$frames/compare.ass" <<'ASS'
Dialogue: 1,0:00:00.00,0:00:05.00,Score,,0,0,0,,{\pos(320,40)\fs32}AI TỰ CHẠY
Dialogue: 1,0:00:00.00,0:00:05.00,Score,,0,0,0,,{\pos(960,40)\fs32\c&H51D4FF&}CHẠM ĐỂ ÁP SÁT
ASS
    ffmpeg -y -loglevel error \
        -framerate 30 -start_number 216 -i "$frames/auto/%05d.jpg" \
        -framerate 30 -start_number 216 -i "$frames/%05d.jpg" \
        -filter_complex "[0:v]crop=400:350:414:184[a];[1:v]crop=400:350:414:184[b];[a][b]hstack=shortest=1,scale=1280:560:flags=lanczos,pad=1280:640:0:80:0x062D31,drawbox=638:0:4:640:0x062D31:t=fill,drawbox=642:75:638:5:0xFFD451:t=fill,ass=$frames/compare.ass:fontsdir=$frames/fonts,format=yuv420p" \
        -frames:v 150 -an -c:v libx264 -preset fast -crf 16 -movflags +faststart Build/GOAT-M2a-Pressing.mp4
fi
