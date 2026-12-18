using UnityEngine;
using UnityEngine.Rendering;

public partial class VisionPitch {
    const int TacticalStride=12;
    readonly Mesh[,] tacticalPoses=new Mesh[2,TacticalStride+1];
    void BuildTacticalTeam(){
        tacticalRoot=Group("Match squad",transform,Vector3.zero);
        // Bake a shared cycle once, without modifying the live striker or his skeleton.
        var preview=Instantiate(players[0],tacticalRoot);
        preview.gameObject.SetActive(true);
        preview.localScale=Vector3.one;
        preview.localRotation=Quaternion.identity;
        var skin=preview.GetComponent<SkinnedMeshRenderer>();
        var bones=skin.bones;
        var kit=skin.sharedMaterial;
        var home=skin.sharedMesh;
        for(int side=0;side<2;side++){
            skin.sharedMesh=side==0?home:OppositionKit();
            for(int pose=0;pose<=TacticalStride;pose++){
                float phase=pose*Mathf.PI*2/TacticalStride;
                float effort=pose==0?0:.87f;
                bones[1].localRotation=Quaternion.Euler(6+effort*8,-Mathf.Cos(phase)*effort*10,0);
                for(int leg=0;leg<2;leg++){
                    int index=leg*2;
                    var angles=RunningLeg(phase+leg*Mathf.PI,effort,0);
                    float swing=Mathf.Cos(phase)*(1-leg*2)*effort;
                    bones[2+index].localRotation=Quaternion.Euler(angles.x,0,0);
                    bones[3+index].localRotation=Quaternion.Euler(angles.y,0,0);
                    bones[6+index].localRotation=Quaternion.Euler(10+42*swing,0,(leg*2-1)*14);
                    bones[7+index].localRotation=Quaternion.Euler(-25-44*effort,0,0);
                }
                var mesh=new Mesh{name="Squad pose "+side+" / "+pose};
                skin.BakeMesh(mesh);
                mesh.UploadMeshData(true);
                tacticalPoses[side,pose]=mesh;
            }
        }
        preview.gameObject.SetActive(false);
        if(Application.isPlaying)Destroy(preview.gameObject);else DestroyImmediate(preview.gameObject);

        BuildTacticalMarks();
        for(int i=0;i<22;i++){
            var player=MakeTacticalMesh("Shirt "+i,tacticalPoses[i/11,0],kit);
            tacticalKits[i]=player;
            tacticalBodies[i]=player.transform;
            tacticalPhases[i]=i*.47f;
        }
    }

    MeshFilter MakeTacticalMesh(string label,Mesh mesh,Material material){
        var obj=Group(label,tacticalRoot,Vector3.zero).gameObject;
        var filter=obj.AddComponent<MeshFilter>();
        filter.sharedMesh=mesh;
        var renderer=obj.AddComponent<MeshRenderer>();
        renderer.sharedMaterial=material;
        renderer.shadowCastingMode=ShadowCastingMode.Off;
        renderer.receiveShadows=false;
        return filter;
    }

    void MoveTacticalBody(int slot,Vector3 position,float heading,float speed){
        var body=tacticalBodies[slot];
        float travel=Vector3.Distance(position,body.position);
        if(travel<3)tacticalPhases[slot]=Mathf.Repeat(tacticalPhases[slot]+travel/(1.06f+.308f*speed),1);
        int pose=speed<.15f?0:1+Mathf.FloorToInt(tacticalPhases[slot]*TacticalStride)%TacticalStride;
        var mesh=tacticalPoses[slot/11,pose];
        if(tacticalKits[slot].sharedMesh!=mesh)tacticalKits[slot].sharedMesh=mesh;
        body.SetPositionAndRotation(position,Quaternion.Euler(0,heading,0));
    }

    // Squad, ball and tap indicators share a flat stadium shader and one mesh upload.
    const int DiscSides=20,DiscVertices=1+3*DiscSides,DiscCount=53;
    readonly Vector3[] markOffsets=new Vector3[DiscCount*DiscVertices];
    readonly Vector3[] markVertices=new Vector3[DiscCount*DiscVertices];
    Mesh tacticalMarks;

    void BuildTacticalMarks(){
        var print=new Material(Resources.Load<Shader>("Stands"));
        var ink=new Color32(3,41,52,255);
        var shadow=new Color32(15,71,61,255);
        var teal=new Color32(15,191,181,255);
        var red=new Color32(241,77,44,255);
        var gold=new Color32(255,212,67,255);
        var paper=new Color32(255,249,221,255);
        var colors=new Color32[markVertices.Length];
        var indices=new int[DiscCount*DiscSides*9];
        var shadeAngle=Quaternion.Euler(0,-44,0);
        void Disc(int index,Color32 fill,Color32 border,float size,bool ring=false){
            int first=index*DiscVertices;
            colors[first]=fill;
            for(int i=0;i<DiscSides;i++){
                float angle=i*2*Mathf.PI/DiscSides;
                var radial=new Vector3(Mathf.Cos(angle),0,Mathf.Sin(angle));
                if(index<22)radial=shadeAngle*new Vector3(.22f*radial.x,0,.74f*radial.z);
                int a=first+i*3+1,b=first+((i+1)%DiscSides)*3+1;
                markOffsets[a]=markOffsets[a+1]=radial*size;
                markOffsets[a+2]=radial;
                colors[a]=fill;colors[a+1]=colors[a+2]=border;
                int k=(index*DiscSides+i)*9;
                indices[k]=ring?a:first;indices[k+1]=b;indices[k+2]=a;
                indices[k+3]=a+1;indices[k+4]=b+1;indices[k+5]=a+2;
                indices[k+6]=a+2;indices[k+7]=b+1;indices[k+8]=b+2;
            }
        }
        for(int i=0;i<22;i++){
            Disc(i,shadow,shadow,1);
            Disc(i+22,i<11?teal:red,ink,.86f);
        }
        Disc(44,gold,ink,.83f);
        Disc(45,paper,ink,.81f);
        Disc(46,ink,ink,1);
        Disc(47,ink,ink,.66f,true);
        Disc(48,gold,gold,.80f,true);
        Disc(49,red,red,.80f,true);
        Disc(50,paper,paper,.80f,true);
        Disc(51,gold,ink,.70f);
        Disc(52,paper,paper,.93f,true);
        tacticalMarks=new Mesh{name="Squad markers"};
        tacticalMarks.MarkDynamic();
        tacticalMarks.vertices=markVertices;
        tacticalMarks.colors32=colors;
        tacticalMarks.triangles=indices;
        tacticalMarks.bounds=new Bounds(Vector3.forward*MidfieldZ,new Vector3(110,100,150));
        MakeTacticalMesh("Pitch markers",tacticalMarks,print);

        // The bowl ends at the upper terrace. Hide the sky under the stadium
        // on panoramic displays without changing the eye-level sky.
        var baseMesh=new Mesh{
            vertices=new[]{new Vector3(-140,-1,-200),new Vector3(-140,-1,140),
                new Vector3(140,-1,140),new Vector3(140,-1,-200)},
            colors32=new[]{ink,ink,ink,ink},
            triangles=new[]{0,1,2,2,3,0}
        };
        MakeTacticalMesh("Stadium base",baseMesh,print);
    }

    void PlaceTacticalMark(int index,Vector3 centre,float scale){
        int first=index*DiscVertices;
        for(int i=first;i<first+DiscVertices;i++)markVertices[i]=centre+scale*markOffsets[i];
    }

    void PositionTacticalMarks(float high){
        float scale=Ease((high-.35f)/.65f);
        for(int i=0;i<22;i++){
            var body=tacticalBodies[i];
            bool visible=(tacticalMask&(1<<i))==0;
            bool shadow=visible && (body.gameObject.activeSelf || i==tacticalDefender);
            var pos=body.position;
            if(visible && !body.gameObject.activeSelf){
                if(i==tacticalDefender)pos=markerBones[0].position;
                else if(i==tacticalPlayer)pos=players[0].position;
                else if(i==tacticalGoalie)pos=hips;
            }
            pos.y=0;
            PlaceTacticalMark(i,pos+new Vector3(.39f,.025f,-.42f),shadow?1:0);
            PlaceTacticalMark(i+22,pos+Vector3.up*.07f,visible?scale*1.03f:0);
            if(i==tacticalPlayer)PlaceTacticalMark(44,pos+Vector3.up*.045f,visible?scale*1.66f:0);
        }
        // Project onto the same sight line just above the squad. The ball can
        // share its owner's anchor, but the shirt must not hide possession.
        float beacon=Ease((high-.54f)/.46f);
        var toEye=(cam.transform.position-ball.position).normalized;
        var centre=ball.position+toEye*2.6f;
        PlaceTacticalMark(45,centre,beacon*1.04f);
        PlaceTacticalMark(46,centre+toEye*.03f,beacon*.32f);
        PositionTapMarks();
        tacticalMarks.SetVertices(markVertices,0,markVertices.Length,MeshUpdateFlags.DontRecalculateBounds);
    }

    void PositionTapMarks(){
        // Collapse unused triangles, keeping the mesh and materials stable.
        System.Array.Clear(markVertices,47*DiscVertices,(DiscCount-47)*DiscVertices);
        if(!liveTap || !momentMatch || momentPhase!=MomentPhase.Watch ||
           tacticalView!="tactical" || !CanTapFrame(momentDisplay))return;
        string role=TapRole;
        if(role!="run" && role!="press" && role!="cover")return;
        Vector3 pos;
        if(role=="press"){
            int slot=(int?)momentDisplay["owner"]??-1;
            if(slot<0 || slot/11==controlled/11)return;
            pos=tacticalBodies[slot].position;
        }else{
            var aim=pendingTap??TapFeedback;
            if(!Present(aim["x"]) || !Present(aim["y"]))return;
            pos=TacticalWorld((float)aim["x"],(float)aim["y"],tacticalDirection);
        }
        var eye=(cam.transform.position-pos).normalized;
        float radius=(role=="press"?2.05f:1.45f)+.80f*(1-Ease((momentTime-tappedAt)/.26f));
        // Keep the centre transparent so the player and ball stay readable.
        PlaceTacticalMark(47,pos+eye*2.15f,radius);
        PlaceTacticalMark(role=="run"?48:role=="press"?49:50,pos+eye*2.20f,radius*.92f);
        if(role=="run")PlaceTacticalMark(51,pos+eye*.16f,.49f);
        // A short ripple remains at the finger while the coloured ring
        // follows the moving target. Narrow it to zero without a new shader.
        float age=(momentTime-tappedAt)/.42f;
        if(age<1){
            float outer=2.9f+2.6f*Ease(age);
            float inner=outer-.39f*(1-age);
            int first=52*DiscVertices;
            for(int i=first+1;i<first+DiscVertices;i+=3){
                var normal=markOffsets[i+2];
                markVertices[i]=markVertices[i+1]=tapGround+normal*inner;
                markVertices[i+2]=tapGround+normal*outer;
            }
        }
    }
}
