using UnityEngine;

public partial class VisionPitch {
    Material grass;
    void PosterGrass(Transform turf){
        var field=Group("Mown stripes",turf,new Vector3(0,-.009f,-PitchLength/2)).gameObject;
        var mesh=new Mesh();
        mesh.vertices=new[]{new Vector3(-48,0,-68),new Vector3(-48,0,68),new Vector3(48,0,68),new Vector3(48,0,-68)};
        mesh.triangles=new[]{0,1,2,2,3,0};
        field.AddComponent<MeshFilter>().sharedMesh=mesh;
        grass=new Material(Resources.Load<Shader>("Grass"));
        var grain=new Texture2D(256,256,TextureFormat.RGBA32,true,true){wrapMode=TextureWrapMode.Repeat,anisoLevel=2};
        var pixels=new Color32[256*256];
        var rng=new System.Random(117);
        for(int i=0;i<pixels.Length;i++){
            byte g=(byte)rng.Next(256);
            pixels[i]=new Color32(g,g,g,255);
        }
        grain.SetPixels32(pixels);grain.Apply(true,true);
        grass.mainTexture=grain;
        var renderer=field.AddComponent<MeshRenderer>();
        renderer.sharedMaterial=grass;
        renderer.shadowCastingMode=UnityEngine.Rendering.ShadowCastingMode.Off;
    }
    void LateUpdate(){
        if(momentMatch)PositionGoalStamp();
        if(!shooting || !grass)return;
        if(farGoal){
            bool visible=cam.transform.position.z>GoalZ-PitchLength+Depth || Mathf.Abs(cam.transform.position.x)>Half+1;
            if(farGoal.gameObject.activeSelf!=visible)farGoal.gameObject.SetActive(visible);
        }
        grass.SetVector("_Ball",ball.position);
        grass.SetVector("_Shooter",players[0].gameObject.activeSelf?players[0].position:Vector3.one*500);
        grass.SetVector("_Keeper",keeperOn && keeper.gameObject.activeSelf?hips:Vector3.one*500);
        grass.SetVector("_Shoulders",keeperOn && keeper.gameObject.activeSelf?neck:Vector3.one*500);
    }
}
