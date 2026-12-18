#if UNITY_EDITOR
using UnityEngine;
using System.IO;
public partial class VisionPitch {
    void FreeKickTests(){
        void Check(bool ok,string why){if(!ok)throw new System.Exception("Free kick "+why);}
        saveRoot=Directory.CreateDirectory(Path.Combine(Application.temporaryCachePath,System.Guid.NewGuid().ToString())).FullName;
        try{
            StartDuel(true);
            for(int i=0;i<4;i++){
                foreach(var rig in wallBones)
                    Check(Mathf.Abs(Vector3.Distance(rig[0].position,spot-Vector3.up*Radius)-9.15f)<.005f,"spacing");
                DuelTouch(7,FreeSpotTab.center,true,false);
            }
            Capture("Build/FreeKick.png");
            var center=new Vector2(W*.5f,218);
            var eye=cam.transform.position;
            void Drag(float dx){
                DuelTouch(3,center,true,false);
                DuelTouch(3,center+Vector2.right*dx,false,true);
            }
            Drag(-100);
            Check(aim.x< -2 && cam.transform.position!=eye && !takingRun && ball.position==spot,"left");
            Drag(200);
            Check(aim.x>2 && !takingRun,"right");
            DuelTouch(3,center,true,false);
            DuelTouch(3,center-Vector2.up*140,false,true);
            Check(takingRun && aim.x==freeAimX,"aimed strike");
            RunUpStep(.45f);Capture("Build/Approach.png");
            RunUpStep(.45f);Check(flying,"release");
            ResetDuel();SetFreeAim(0);
            void TryShot(float x,float y,float lift){
                aim=new Vector2(x,y);strength=.95f;technique=0;contact=new Vector2(0,lift);
                FireFlick();
                int before=attempts;
                RunUpStep(.55f);
                Check(takingRun && !flying && ball.position==spot && clock==0 && attempts==before,"approach");
                RunUpStep(ApproachTime-.54f);
                Check(!takingRun && flying && attempts==before+1,"contact");
                for(int i=0;i<260 && flying;i++)AdvanceShot(.02f);
                for(int i=0;i<42;i++)AdvanceShot(.016f);
            }
            TryShot(1.5f,1,.12f);
            Check(outcome=="WALL","block "+outcome);
            var finish=arrival;var count=clip.Count;
            DuelTouch(2,SaveTab.center,true,false);
            DuelTouch(2,SaveTab.center,true,false);
            var files=HighlightFiles();
            Check(files.Length==1 && highlightStatus==1,"save once");
            LeaveDuel();
            Check(LoadHighlight(files[0]) && replaying && viewingHighlight && freeKick && clip.Count==count,"load");
            Seek(finish);
            Check(outcome=="WALL" && wallBones[0][0].position.y>.12f,"jump playback");
            DuelTouch(2,ReturnTab.center,true,false);
            Check(!duel && !viewingHighlight && !wallGroup.gameObject.activeSelf,"close");
            File.WriteAllBytes(files[0],new byte[52]);
            Check(!LoadHighlight(files[0]) && !duel,"corrupt file");
            StartDuel(true);
            TryShot(-3,1.35f,.02f);
            Check(outcome!="WALL" && ball.position.z>GoalZ-4,"open side "+outcome);
            var last=clip[clip.Count-1];
            BeginReplay();
            ReplayInput(2,SaveTab.center,true,false);
            Check(highlightStatus==1,"save from replay");
            LeaveDuel();
            Check(LoadHighlight(HighlightFiles()[0]),"open second highlight");
            Seek(Duration);
            Check(Vector3.Distance(ball.position,last.position)<.001f,"end pose");
            CloseHighlight();
            Debug.Log("FREE KICK AND HIGHLIGHT TESTS PASS");
        }finally{Directory.Delete(saveRoot,true);saveRoot=null;}
    }
}
#endif
