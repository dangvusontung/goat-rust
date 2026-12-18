using System.Collections.Generic;
using UnityEngine;

public partial class VisionPitch
{
    const float Depth=1.7f, PulseDuration=1.55f;
    Mesh netMesh;
    Vector3[] knots, deformed, ribbons;
    int[] threads;
    float[] weights, delays;
    Vector3 hitNormal, hitPoint, returnSpeed;
    float pulseAge, pocket, afterTime;
    bool netHit;

    // One dynamic mesh for all four panels. Duplicate seam knots use identical world-space waves.
    void MakeNet(){
        var nodes=new List<Vector3>();
        var links=new List<int>();
        void Panel(Vector3 origin,Vector3 width,Vector3 height,int nx,int ny){
            for(int y=0;y<=ny;y++)for(int x=0;x<=nx;x++){
                int i=nodes.Count;
                nodes.Add(origin+width*(x/(float)nx)+height*(y/(float)ny));
                if(x>0){links.Add(i-1);links.Add(i);}
                if(y>0){links.Add(i-nx-1);links.Add(i);}
            }
        }
        Panel(new Vector3(-Half,0,Depth),Vector3.right*2*Half,Vector3.up*Bar,36,12);
        Panel(new Vector3(-Half,Bar,0),Vector3.right*2*Half,Vector3.forward*Depth,36,8);
        foreach(int s in new[]{-1,1})
            Panel(new Vector3(s*Half,0,0),Vector3.forward*Depth,Vector3.up*Bar,8,12);
        knots=nodes.ToArray();threads=links.ToArray();
        deformed=new Vector3[knots.Length];weights=new float[knots.Length];delays=new float[knots.Length];
        ribbons=new Vector3[2*threads.Length];
        var tris=new int[threads.Length*3];
        var normals=new Vector3[ribbons.Length];
        for(int i=0;i<ribbons.Length;i++)normals[i]=Vector3.back;
        for(int i=0;i<threads.Length/2;i++){
            int a=4*i,b=6*i;
            tris[b]=a;tris[b+1]=a+1;tris[b+2]=a+2;
            tris[b+3]=a+2;tris[b+4]=a+1;tris[b+5]=a+3;
        }
        var obj=Group("Elastic net",goal,Vector3.zero).gameObject;
        netMesh=new Mesh{name="Goal net"};
        netMesh.MarkDynamic();
        obj.AddComponent<MeshFilter>().sharedMesh=netMesh;
        var renderer=obj.AddComponent<MeshRenderer>();
        netRenderer=renderer;
        renderer.sharedMaterial=new Material(surface){color=Hue("B8DEDE")};
        renderer.shadowCastingMode=UnityEngine.Rendering.ShadowCastingMode.Off;
        ResetNet();
        netMesh.normals=normals;netMesh.triangles=tris;
        netMesh.bounds=new Bounds(new Vector3(0,1.2f,1),new Vector3(10,5,5));
    }
    void ResetNet(){
        netHit=false;afterTime=0;pulseAge=PulseDuration;
        System.Array.Copy(knots,deformed,knots.Length);
        UploadNet();
    }
    void UploadNet(){
        // Camera-facing strips keep even the roof and side cords visible.
        Vector3 eye=cam.transform.position-goal.position;
        for(int i=0;i<threads.Length;i+=2){
            Vector3 a=deformed[threads[i]], b=deformed[threads[i+1]];
            Vector3 edge=Vector3.Cross(b-a,eye-a).normalized*.009f;
            ribbons[2*i]=a-edge;ribbons[2*i+1]=a+edge;
            ribbons[2*i+2]=b-edge;ribbons[2*i+3]=b+edge;
        }
        netMesh.vertices=ribbons;
    }
    void Impact(Vector3 p,Vector3 normal){
        netHit=true;hitNormal=normal;hitPoint=p;pulseAge=0;
        pocket=Mathf.Clamp(Vector3.Dot(speed,normal)*.031f,.18f,.89f);
        returnSpeed=speed*.2f-normal*(Vector3.Dot(speed,normal)*.43f);
        if(normal.z==0)returnSpeed.z=-Mathf.Abs(returnSpeed.z)*.65f;
        for(int i=0;i<knots.Length;i++){
            Vector3 k=knots[i];
            float d=Vector3.Distance(k,p-goal.position+normal*Radius);
            float fixedEdge=Mathf.Clamp01(k.z*3)*Mathf.Clamp01(k.y*5);
            if(Mathf.Abs(k.x)>=Half-.001f && k.z>=Depth-.001f)fixedEdge=0;
            weights[i]=fixedEdge*Mathf.Exp(-d*1.14f);
            delays[i]=d*.055f;
        }
    }
    void Ripple(){
        for(int i=0;i<knots.Length;i++){
            float t=Mathf.Max(0,pulseAge-delays[i]);
            float wave=pocket*weights[i]*Mathf.Sin(21*t)*Mathf.Exp(-4.4f*t);
            var k=knots[i];
            var inward=Vector3.ProjectOnPlane(hitPoint-goal.position-k,hitNormal);
            deformed[i]=k+wave*(hitNormal+.58f*inward);
        }
        UploadNet();
    }
    void BeginRebound(string result){
        afterTime=0;
        if(result=="POST"||result=="CROSSBAR"){
            Vector3 p=ball.position;
            var axis=result=="POST"?new Vector3(Mathf.Sign(p.x)*(Half+.06f),p.y,GoalZ)
                                    :new Vector3(p.x,Bar+.06f,GoalZ);
            speed=Vector3.Reflect(speed,(p-axis).normalized)*.64f;
        }
    }
    void AfterShot(float dt){
        if(outcome=="" || afterTime>=5)return;
        if(keeperCaught){
            if(ChestAnchor(GetKeeperZones(shotZones),out var chest))ball.position=chest;
            return;
        }
        float oldAge=pulseAge;
        carry+=dt;
        while(carry>=StepTime){
            carry-=StepTime;afterTime+=StepTime;
            var p=ball.position;
            if(netHit){
                pulseAge+=StepTime;
                // The ball travels with the stretching pocket until the net recoils.
                if(pulseAge<.146f){
                    ball.position=hitPoint+hitNormal*(pocket*Mathf.Sin(21*pulseAge)*Mathf.Exp(-4.4f*pulseAge));
                    continue;
                }
                if(pulseAge-StepTime<.146f)speed=returnSpeed;
            }
            StepBall(ref p,ref speed,ref omega);
            if(!netHit && outcome=="GOAL"){
                if(Mathf.Abs(p.x)>Half-Radius){
                    p.x=Mathf.Sign(p.x)*(Half-Radius);
                    Impact(p,Vector3.right*Mathf.Sign(p.x));
                }else if(p.y>Bar-Radius){
                    p.y=Bar-Radius;Impact(p,Vector3.up);
                }else if(p.z>GoalZ+Depth-Radius){
                    p.z=GoalZ+Depth-Radius;Impact(p,Vector3.forward);
                }
            }
            ball.Rotate(omega,omega.magnitude*Mathf.Rad2Deg*StepTime,Space.World);
            ball.position=p;
        }
        if(netHit && pulseAge<PulseDuration)Ripple();
        else if(netHit && oldAge<PulseDuration){
            System.Array.Copy(knots,deformed,knots.Length);UploadNet();
        }
    }
}
