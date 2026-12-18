using System;
using System.IO;
using System.Security.Cryptography;
using System.Text;
using UnityEngine;

public partial class VisionPitch
{
    [Serializable]
    sealed class Highlight {
        public int version,style;
        public bool wall,keeper,net,defended;
        public string result;
        public Vector2 point,target,touch;
        public float power,velocity,finish,hit,depth;
        public Vector3 glove,impact,normal,momentum;
        public Sample[] samples;
    }

    bool viewingHighlight;
    int savedView,savedRate,savedStriker,savedFreeSpot;
    float savedStrength,savedLaunchSpeed;
    string HighlightDirectory=>Path.Combine(saveRoot??Application.persistentDataPath,"highlights");
    const int MaxHighlightBytes=8*1024*1024;

    string[] HighlightFiles(){
        try{
            if(!Directory.Exists(HighlightDirectory))return Array.Empty<string>();
            var files=Directory.GetFiles(HighlightDirectory,"*.goatclip");
            Array.Sort(files,StringComparer.Ordinal);
            Array.Reverse(files);
            return files;
        }catch(Exception e){
            Debug.LogWarning("Highlight listing failed: "+e.Message);
            return Array.Empty<string>();
        }
    }

    bool SaveHighlight(){
        if(viewingHighlight || flying || string.IsNullOrEmpty(outcome) || clip.Count<2)return false;
        string temp=null;
        try{
            var data=new Highlight{
                version=1,style=technique,momentum=duel?strikeMomentum:Vector3.zero,wall=freeKick,defended=hasMarker,keeper=keeperOn,net=netHit,
                result=outcome,point=selectedPoint,target=aim,touch=contact,power=strength,
                velocity=launchSpeed,finish=arrival,hit=keeperHitTime,glove=keeperHitPoint,
                impact=hitPoint,normal=hitNormal,depth=pocket,samples=clip.ToArray()
            };
            byte[] payload=Encoding.UTF8.GetBytes(JsonUtility.ToJson(data));
            if(payload.Length+32>MaxHighlightBytes)return false;
            Directory.CreateDirectory(HighlightDirectory);
            string stamp=DateTime.UtcNow.ToString("yyyyMMdd-HHmmss-fffffff",System.Globalization.CultureInfo.InvariantCulture);
            string path=Path.Combine(HighlightDirectory,stamp+"_"+Guid.NewGuid().ToString("N")+".goatclip");
            temp=path+".tmp";
            using(var hash=SHA256.Create())
            using(var stream=new FileStream(temp,FileMode.CreateNew,FileAccess.Write)){
                stream.Write(hash.ComputeHash(payload),0,32);
                stream.Write(payload,0,payload.Length);
                stream.Flush(true);
            }
            File.Move(temp,path);
            return true;
        }catch(Exception e){
            Debug.LogWarning("Highlight save failed: "+e.Message);
            if(temp!=null){
                try{File.Delete(temp);}catch(Exception cleanup){Debug.LogWarning(cleanup.Message);}
            }
            return false;
        }
    }

    Highlight ReadHighlight(string path){
        if(string.IsNullOrEmpty(path) || Path.GetExtension(path)!=".goatclip" ||
            Path.GetDirectoryName(Path.GetFullPath(path))!=Path.GetFullPath(HighlightDirectory))return null;
        long length=new FileInfo(path).Length;
        if(length<=32 || length>MaxHighlightBytes)return null;
        byte[] bytes=File.ReadAllBytes(path);
        using(var hash=SHA256.Create()){
            byte[] digest=hash.ComputeHash(bytes,32,bytes.Length-32);
            for(int i=0;i<32;i++)if(bytes[i]!=digest[i])return null;
        }
        var data=JsonUtility.FromJson<Highlight>(Encoding.UTF8.GetString(bytes,32,bytes.Length-32));
        if(data==null || data.version!=1 || data.samples==null || data.samples.Length<2 ||
            data.style<0 || data.style>=Vietnamese.Length || string.IsNullOrEmpty(data.result) ||
            !(data.point.y>0 && data.point.y<=PitchLength+Radius && Mathf.Abs(data.point.x)<=65))return null;
        float previous=-1;
        foreach(var sample in data.samples){
            if(!(sample.time>previous && sample.time<=60))return null;
            previous=sample.time;
        }
        return data.samples[0].time==0 && data.finish>0 && data.finish<=previous?data:null;
    }

    bool LoadHighlight(string path){
        if(viewingHighlight || duel || replaying || flying)return false;
        Highlight data;
        try{data=ReadHighlight(path);}
        catch(Exception e){Debug.LogWarning("Highlight read failed: "+e.Message);return false;}
        if(data==null)return false;

        savedView=view;savedRate=rate;savedStriker=strikerIndex;savedFreeSpot=freeSpot;
        savedStrength=strength;savedLaunchSpeed=launchSpeed;
        StartDuel(data.wall,data.defended);
        viewingHighlight=true;
        strikeMomentum=data.momentum;
        keeperOn=data.keeper;
        keeper.gameObject.SetActive(keeperOn);
        aim=data.target;technique=data.style;strength=data.power;contact=data.touch;
        PlacePoint(data.point,-1);
        if(data.wall)SetupWall();
        launchSpeed=data.velocity;outcome=data.result;arrival=data.finish;
        keeperHitPoint=data.glove;keeperHitTime=data.hit;
        if(data.net){
            // Impact rebuilds the distance delays and edge weights for the current mesh.
            Impact(data.impact,data.normal);
            pocket=data.depth;
        }
        clip.AddRange(data.samples);
        BeginReplay();
        if(replaying)return true;
        CloseHighlight();
        return false;
    }

    void CloseHighlight(){
        if(!viewingHighlight)return;
        viewingHighlight=false;
        LeaveDuel();
        view=savedView;rate=savedRate;strikerIndex=savedStriker;freeSpot=savedFreeSpot;
        strength=savedStrength;launchSpeed=savedLaunchSpeed;
    }
}
