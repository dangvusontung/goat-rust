using UnityEngine;
using System.Collections.Generic;

public partial class VisionPitch
{
    Transform smallPitch;
    const float PitchLength=105,PitchSide=34;
    const float BoxDepth=16.5f, SixDepth=5.5f, MarkDistance=11f, ArcRadius=9.15f;
    static float ArcLimit=>Mathf.Acos((BoxDepth-MarkDistance)/ArcRadius);

    // Goal-local coordinates. Positive depth runs back towards midfield.
    void TrainingPitch(){
        var turf=Group("Training pitch",goal,Vector3.zero);
        PosterGrass(turf);
        PosterStands(turf);
        PosterSky(turf);

        // One flat mesh keeps the chalk from casting shadows or showing seams.
        var vertices=new List<Vector3>();
        var triangles=new List<int>();
        void Paint(float x,float d,float w,float h,float angle=0){
            int n=vertices.Count;
            var center=new Vector3(x,0,-d);
            var right=new Vector3(Mathf.Cos(angle),0,Mathf.Sin(angle))*w*.5f;
            var up=new Vector3(-Mathf.Sin(angle),0,Mathf.Cos(angle))*h*.5f;
            vertices.Add(center-right-up);vertices.Add(center-right+up);
            vertices.Add(center+right+up);vertices.Add(center+right-up);
            triangles.AddRange(new[]{n,n+1,n+2,n,n+2,n+3});
        }
        void Arc(float x,float d,float radius,float start,float end){
            int count=Mathf.CeilToInt((end-start)*radius/.24f);
            float step=(end-start)/count;
            for(int i=0;i<count;i++){
                float a=start+(i+.5f)*step;
                Paint(x+radius*Mathf.Sin(a),d+radius*Mathf.Cos(a),radius*step+.02f,.12f,a);
            }
        }
        Paint(0,PitchLength/2,2*PitchSide,.12f);
        Arc(0,PitchLength/2,ArcRadius,0,2*Mathf.PI);
        foreach(int s in new[]{-1,1})Paint(s*(PitchSide-.06f),PitchLength/2,.12f,PitchLength);
        foreach(float end in new[]{0f,PitchLength}){
            float sign=end==0?1:-1;
            float turn=end==0?0:Mathf.PI;
            Paint(0,end,2*PitchSide,.12f);
            Arc(0,end+sign*MarkDistance,ArcRadius,turn-ArcLimit,turn+ArcLimit);
            foreach(int s in new[]{-1,1}){
                float a=s*sign<0?0:-Mathf.PI/2;
                Arc(s*PitchSide,end,1,turn+a,turn+a+Mathf.PI/2);
            }
            foreach(float depth in new[]{SixDepth,BoxDepth}){
                float width=Half+depth;
                Paint(0,end+sign*depth,2*width,.12f);
                foreach(int s in new[]{-1,1})Paint(s*(width-.06f),end+sign*depth/2,.12f,depth);
            }
        }
        foreach(float d in new[]{MarkDistance,PitchLength/2,PitchLength-MarkDistance})
            Shape(turf,new Vector3(0,0,-d),new Vector3(.22f,.003f,.22f),White,PrimitiveType.Cylinder);
        var lines=Group("Pitch markings",turf,Vector3.zero).gameObject;
        var mesh=new Mesh();
        mesh.SetVertices(vertices);mesh.SetTriangles(triangles,0);mesh.RecalculateNormals();
        lines.AddComponent<MeshFilter>().sharedMesh=mesh;
        var renderer=lines.AddComponent<MeshRenderer>();
        renderer.sharedMaterial=mats[White];
        renderer.shadowCastingMode=UnityEngine.Rendering.ShadowCastingMode.Off;
    }
}
