using UnityEngine;
public partial class VisionPitch {
    bool attackDemo;
    int attackPhase;
    float attackTime;
    void OpenAttackDemo(){
        attackDemo=true;attackTime=0;attackPhase=0;Go(Page.Pitch);
    }
    void TickAttack(){
        attackTime+=Mathf.Min(.05f,Time.unscaledDeltaTime);
        if(attackPhase==0&&attackTime>=2)attackPhase=1;
        if(attackPhase==2&&attackTime>=1.7f)attackPhase=4;
        if(attackPhase==3&&attackTime>=.85f)attackPhase=5;
    }
    void DrawAttack(){
        var r=Row(260);
        float unit=Mathf.Min(260f/396,panelWidth*.52f/360);
        r.width=360*unit;r.height=396*unit;
        Vector2 P(float x,float y)=>r.position+unit*new Vector2(x,y);
        for(int i=0;i<9;i++)Fill(new Rect(P(0,i*44),unit*new Vector2(360,44)),Hue(i%2==0?"086553":"127963"));
        var chalk=Hue("FFF1CA");
        BoardStroke(new Rect(P(14,44),unit*new Vector2(332,352)),chalk);
        BoardStroke(new Rect(P(42,44),unit*new Vector2(276,159)),chalk);
        BoardStroke(new Rect(P(104,44),unit*new Vector2(152,58)),chalk);
        BoardStroke(new Rect(P(136,16),unit*new Vector2(88,28)),chalk,2);
        for(int i=1;i<12;i++)Fill(new Rect(P(136+i*7,16),new Vector2(.65f,28*unit)),chalk);
        Spot(P(180,151),4,chalk);
        float run=attackPhase==0?attackTime/2:1;
        bool pass=attackPhase==2||attackPhase==4,shot=attackPhase==3||attackPhase==5;
        float t=attackTime;
        var me=Vector2.Lerp(P(305,352),P(264,174),run);
        var nine=Vector2.Lerp(P(70,313),P(90,184),run);
        var gk=Vector2.Lerp(P(180,67),P(206,72),run);
        var from=me-unit*new Vector2(9,19+8*Mathf.Abs(Mathf.Sin(run*6*Mathf.PI)));
        var at=from;
        if(pass){
            nine=Vector2.Lerp(nine,P(121,130),t/.85f);
            gk=Vector2.Lerp(gk,P(179,72),(t-.7f)/.7f);
            at=t<.85f?Vector2.Lerp(from,P(133,115),t/.85f):Vector2.Lerp(P(133,115),P(148,29),(t-.85f)/.58f);
        }else if(shot){
            gk=Vector2.Lerp(gk,P(219,77),t/.6f);at=Vector2.Lerp(from,P(222,90),t/.6f);
        }else if(attackPhase==1)for(int j=1;j<=10;j++){
            Spot(Vector2.Lerp(from,P(133,115),j*.1f),3,Hue("FFDF73"));Spot(Vector2.Lerp(from,P(222,90),j*.1f),3,chalk);
        }
        ShirtToken(Vector2.Lerp(P(188,277),P(186,184),run),4,18,"FF896A",false);
        ShirtToken(Vector2.Lerp(P(249,376),P(290,227),run),5,18,"FF896A",false);
        ShirtToken(gk,1,18,"FBD45B",false);ShirtToken(nine,9,18,"7CD5FF",false);ShirtToken(me,7,18,"7CD5FF",true);
        Spot(at,10,Hue("062D31"));Spot(at,7,chalk);
        float x=r.xMax+12,w=panelWidth-x;
        TextAt(new Rect(x,0,w,44),"78′   /   PHẢN CÔNG   ·   SỐ 7",13,"FFD451",true);
        TextAt(new Rect(x,47,w,62),new[]{"Tiến vào vòng cấm","Chuyền hay sút?","Căng ngang!","Dứt điểm!","Vào!   1–0","Cản phá!   0–0"}[attackPhase],20,"FFF1CA",true);
        TextAt(new Rect(x,110,w,115),new[]{"Số 9 đang chạy bên trái.","Thủ môn đang khép góc gần.","Số 9 lao vào đệm bóng.","Số 7 nhắm góc gần.","Bạn kiến tạo cho số 9.","Thủ môn bắt gọn cú sút."}[attackPhase],15);
        if(attackPhase==1){
            int action=Pair("Chuyền","Sút");
            if(action>=0){attackTime=0;attackPhase=action+2;}
        }else if(attackPhase>=4&&ActionRow("Chơi lại",true))OpenAttackDemo();
    }
}
