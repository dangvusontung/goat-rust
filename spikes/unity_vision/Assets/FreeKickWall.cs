using UnityEngine;

public partial class VisionPitch
{
    Transform wallGroup;
    readonly Transform[][] wallBones=new Transform[4][];
    float wallTime;

    Mesh oppositionKit;
    Mesh OppositionKit(){
        if(oppositionKit)return oppositionKit;
        var kit=Instantiate(players[0].GetComponent<SkinnedMeshRenderer>().sharedMesh);
        var colors=kit.colors32;
        for(int j=0;j<colors.Length;j++){
            var c=colors[j];
            if(c.r<20 && c.g>50)colors[j]=c.g>90?new Color32(219,67,39,255):new Color32(115,40,34,255);
        }
        kit.colors32=colors;
        oppositionKit=kit;
        return kit;
    }

    void SetupWall(){
        if(!freeKick){
            if(wallGroup)wallGroup.gameObject.SetActive(false);
            return;
        }
        if(!wallGroup){
            wallGroup=Group("Free kick wall",goal,Vector3.zero);
            var kit=OppositionKit();
            for(int i=0;i<4;i++){
                var body=Instantiate(players[0],wallGroup);
                body.gameObject.SetActive(true);
                var skin=body.GetComponent<SkinnedMeshRenderer>();
                skin.sharedMesh=kit;
                wallBones[i]=skin.bones;
            }
        }
        wallGroup.gameObject.SetActive(true);
        var origin=spot-Vector3.up*Radius;
        var forward=(Vector3.forward*GoalZ-origin).normalized;
        var right=Vector3.Cross(Vector3.up,forward);
        float shade=spot.x<0?-1.04f:1.04f;
        for(int i=0;i<4;i++){
            var line=(forward*9.15f+right*(shade+(i-1.5f)*.565f)).normalized;
            wallBones[i][0].SetPositionAndRotation(origin+line*9.15f,Quaternion.LookRotation(-line));
        }
        PoseWall(0);
    }

    static float WallHeight(int i,float time){
        float t=Mathf.Max(0,time-.103f-.013f*((i*3)%4));
        return Mathf.Max(0,t*(2.43f+.09f*i-4.905f*t));
    }

    void PoseWall(float time){
        if(!freeKick || !wallGroup)return;
        wallTime=time;
        for(int i=0;i<4;i++){
            var bones=wallBones[i];
            var pos=bones[0].position;
            pos.y=WallHeight(i,time);
            bones[0].position=pos;
            float lift=pos.y/.38f;
            bones[1].localRotation=Quaternion.Euler(7-6*lift,i*3-5,0);
            for(int j=0;j<2;j++){
                float side=j*2-1;
                bones[2+j*2].localRotation=Quaternion.Euler(-6+5*lift,0,side*2);
                bones[3+j*2].localRotation=Quaternion.Euler(12-9*lift,0,0);
                bones[6+j*2].localRotation=Quaternion.Euler(-14,0,side*4);
                bones[7+j*2].localRotation=Quaternion.Euler(-22-8*j,0,-side*44);
            }
        }
    }

    bool BlockWall(Vector3 start,ref Vector3 p,ref Vector3 velocity,ref Vector3 spin,float dt){
        if(!freeKick || !wallGroup || !wallGroup.gameObject.activeSelf || dt<=0)return false;
        var end=p;
        KeeperHit first=default;
        first.fraction=1;
        bool blocked=false;
        for(int i=0;i<4;i++){
            var bones=wallBones[i];
            var body=bones[0];
            var motion=Vector3.up*((body.position.y-WallHeight(i,wallTime-dt))/dt);
            void Test(Vector3 a,Vector3 b,float r){
                var zone=new KeeperZone{a=a,b=b,radius=r,velocityA=motion,velocityB=motion};
                if(SweepZone(start,end,zone,dt,first.fraction,out var hit)){
                    first=hit;
                    blocked=true;
                }
            }
            var head=bones[1].TransformPoint(0,.745f,0);
            Test(head,head,.145f);
            Test(bones[1].position,bones[1].TransformPoint(0,.42f,0),.205f);
            Test(bones[6].position,bones[8].position,.095f);
            for(int j=0;j<2;j++){
                var knee=bones[3+j*2];
                Test(bones[2+j*2].position,knee.position,.096f);
                Test(knee.position,knee.TransformPoint(0,-.425f,.045f),.079f);
                Test(bones[6+j*2].position,bones[7+j*2].position,.076f);
            }
        }
        if(!blocked)return false;
        var relative=velocity-first.velocity;
        var normal=Vector3.Project(relative,first.normal);
        velocity=first.velocity+.62f*(relative-normal)-.32f*normal;
        spin*=.45f;
        p=first.point+first.normal*(Radius+.001f)+velocity*((1-first.fraction)*dt);
        if(p.y<Radius){
            p.y=Radius;
            velocity.y=Mathf.Max(0,velocity.y);
        }
        return true;
    }
}
