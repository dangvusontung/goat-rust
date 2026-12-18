using UnityEngine;

public partial class VisionPitch
{
    // Standalone drill profiles, using the four shooting attributes from goat-core.
    enum Specialty { Outside, Inside, Power, Standard }
    readonly struct Striker {
        public readonly string name;
        public readonly float finishing,longShots,power,curve;
        public readonly Specialty trait;
        public readonly float sprintSpeed,accelerationScale,turnScale,cutLoss,leadOffset,recovery;
        public Striker(string label,float f,float l,float p,float c,Specialty t,
            float sprint=100,float acceleration=70,float agility=70,float balance=70,
            float closeControl=70,float ballControl=70){
            name=label;finishing=f;longShots=l;power=p;curve=c;trait=t;
            sprintSpeed=7.1f-(100-sprint)*.012f;
            accelerationScale=1+(acceleration-70)*.003f;
            turnScale=1+(agility-70)*.003f;
            cutLoss=.76f-(balance-70)*.002f;
            leadOffset=(70-closeControl)*.0008f;
            recovery=9+(ballControl-70)*.04f;
        }
    }
    static readonly Striker[] squad={
        new Striker("07  ·  Má ngoài",88,85,84,94,Specialty.Outside),
        new Striker("10  ·  Cứa lòng",95,76,75,89,Specialty.Inside),
        new Striker("09  ·  Nã đại bác",78,95,97,67,Specialty.Power)
    };
    int strikerIndex;
    Striker careerPlayer;
    Striker Current=>momentMatch?momentStriker:strikerIndex==squad.Length?careerPlayer:squad[strikerIndex];
    Rect PlayerTab=>new Rect(HudLeft,146,186,76);
    void PlayerHud(){
        var r=PlayerTab;
        Fill(new Rect(r.x+2,r.y+3,r.width,r.height),HudShadow);
        Fill(r,HudInk);
        Fill(new Rect(r.x,r.y,r.width,27),HudGold);
        HudHalftone(new Rect(r.xMax-45,r.y,45,27),HudInk,.21f);
        var name=Current.name;
        if(name.Length>20)name=name.Substring(0,19)+"…";
        HudType(new Rect(r.x+8,r.y,151,27),name,HudInk,14,TextAnchor.MiddleLeft);
        HudType(new Rect(r.xMax-25,r.y,22,25),"›",HudInk,22);
        void Stat(float x,float y,string title,float value){
            HudType(new Rect(x,y,56,20),title,HudCream,10,TextAnchor.MiddleLeft);
            HudType(new Rect(x+55,y,23,20),value.ToString("0"),HudGold,12,TextAnchor.MiddleRight);
            Fill(new Rect(x,y+19,78,1.6f),HudField);
            Fill(new Rect(x,y+19,78*Mathf.Clamp01(value/100),1.6f),HudMint);
        }
        Stat(r.x+9,r.y+27,"Dứt điểm",Current.finishing);
        Stat(r.x+99,r.y+27,"Sút xa",Current.longShots);
        Stat(r.x+9,r.y+49,"Lực sút",Current.power);
        Stat(r.x+99,r.y+49,"Độ xoáy",Current.curve);
    }
    float TopSpeed(int style){
        float factor=1+(Current.power-84)*.004f;
        if(style==0 && Current.trait==Specialty.Power)factor+=.055f;
        return MaxSpeed[style]*factor;
    }
    float Bend(int style){
        bool signature=style==2 && Current.trait==Specialty.Outside ||
                       style==1 && Current.trait==Specialty.Inside;
        return (.55f+.004f*Current.curve)*(signature?1.08f:1);
    }
    float Spread(float distance){
        float skill=Mathf.Lerp(Current.finishing,Current.longShots,Mathf.InverseLerp(14,23,distance));
        return (100-skill)*.00042f*(.5f+strength);
    }
    void PoseStriker(float time,bool charging=false){
        var body=players[0];
        var facing=Quaternion.LookRotation(new Vector3(aim.x-spot.x,0,Mathf.Max(.01f,GoalZ-spot.z)));
        float wind=charging?Ease(Load*4):0;
        float kick=time<0?0:Mathf.Sin(Mathf.Clamp01(time/.16f)*Mathf.PI*.5f)*(1-Ease((time-.16f)/.40f));
        float swing=time<0?-6+24*wind:-9-49*kick;
        chest.localRotation=Quaternion.Euler(6+9*wind+13*kick,22*wind-29*kick,4+8*wind);
        jointsOutfield[0,0].localRotation=Quaternion.Euler(14,0,0);
        jointsOutfield[0,1].localRotation=Quaternion.Euler(time<0?18+57*wind:10+21*kick,0,0);
        jointsOutfield[0,2].localRotation=Quaternion.Euler(-30-26*kick,0,0);
        jointsOutfield[0,3].localRotation=Quaternion.Euler(-24-22*wind,0,0);
        body.SetPositionAndRotation(spot-Vector3.up*Radius+facing*new Vector3(-.19f,0,time<0 && !duel?-.26f:-.36f),facing);
        limbs[0,0].localRotation=Quaternion.Euler(-8,0,-5);
        limbs[0,1].localRotation=Quaternion.Euler(swing,0,0);
        limbs[0,2].localRotation=Quaternion.Euler(-swing*.55f,0,-28-18*wind);
        limbs[0,3].localRotation=Quaternion.Euler(swing*.55f,0,26+16*kick);
        if(duel && !freeKick && time>=0 && strikeMomentum.sqrMagnitude>.01f){
            // Carry through the strike, then take a settling step.
            float follow=Mathf.Min(time,.44f);
            body.position+=strikeMomentum*(follow*(1-.5f*follow/.44f));
            float stride=Mathf.Sin(Mathf.PI*Ease((time-.10f)/.36f));
            limbs[0,0].localRotation*=Quaternion.Euler(-28*stride,0,0);
            jointsOutfield[0,0].localRotation*=Quaternion.Euler(39*stride,0,0);
            chest.localRotation*=Quaternion.Euler(8*stride,0,0);
        }
    }
}
