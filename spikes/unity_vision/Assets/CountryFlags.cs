using UnityEngine;
using System.Collections.Generic;
using Newtonsoft.Json.Linq;

public partial class VisionPitch {
    Texture2D flagAtlas;
    readonly Dictionary<string,int> flagIndex=new Dictionary<string,int>();
    void Flag(string country,Rect rect){
        if(!flagAtlas){
            flagAtlas=Resources.Load<Texture2D>("Flags");
            int i=0;
            foreach(var c in JObject.Parse(Resources.Load<TextAsset>("nationality_display").text).Properties())
                flagIndex.Add(c.Name,i++);
        }
        if(country!=null&&flagIndex.TryGetValue(country,out int slot))
            GUI.DrawTextureWithTexCoords(rect,flagAtlas,new Rect(slot%16/16f,1-(slot/16+1)/16f,1/16f,1/16f));
    }
    bool NationRow(string name,bool selected){
        var r=Row(39);
        if(r.yMax<scroll.y||r.y>scroll.y+320)return false;
        Fill(r,Hue(selected?Gold:"104541"));
        Flag(name,new Rect(9,r.y+1,37,37));
        Type(new Rect(56,r.y,r.width-68,r.height),name,16,selected?Petrol:Parchment,TextAnchor.MiddleLeft,StrongFace);
        return Hit(r);
    }
}
