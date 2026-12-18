Shader "GOAT/Grass" {
Properties { _MainTex ("Paper",2D)="gray"{} }
SubShader {
 Pass {
    CGPROGRAM
    #pragma vertex vert
    #pragma fragment frag
    #include "UnityCG.cginc"
    struct Out {float4 pos:SV_POSITION;float2 world:TEXCOORD0;};
    sampler2D _MainTex;
    float3 _Ball,_Shooter,_Keeper,_Shoulders;
    Out vert(appdata_base v){
        Out o;
        o.pos=UnityObjectToClipPos(v.vertex);
        o.world=mul(unity_ObjectToWorld,v.vertex).xz;
        return o;
    }
    half stroke(float2 p,float2 a,float2 b,float r){
        float2 d=b-a;
        float2 q=p-a-d*saturate(dot(p-a,d)/max(.0001,dot(d,d)));
        return 1-smoothstep(r*.74,r,length(q));
    }
    half4 frag(Out i):SV_Target{
        float2 p=i.world;
        float2 g=p-float2(0,13);
        half stripe=step(.5,frac(-g.y/10.5));
        half3 color=lerp(half3(.215,.575,.362),half3(.277,.632,.379),stripe);
        half sun=saturate(.48-g.x*.016-g.y*.009);
        color+=half3(.21,.114,.003)*sun;
        half edge=max(abs(g.x)-34,abs(g.y+52.5)-52.5);
        color=lerp(color,half3(.076,.342,.28),.64*step(.08,edge));
        // Cantilever shadow over one touchline and a broken band behind goal.
        float shade=max(g.x-.47*max(g.y,-48)-28,g.y+g.x*.23-1.8);
        color*=lerp(half3(1,1,1),half3(.54,.76,.88),smoothstep(-.02,.02,shade));
        half fiber=tex2D(_MainTex,p*float2(.17,.39)).r-.5;
        half paper=tex2D(_MainTex,i.pos.xy/256).r-.5;
        color+=(fiber*.098+paper*.036);
        float2 cast=float2(.62,-.64);
        half shadow=stroke(p,_Shooter.xz,_Shooter.xz+cast*1.55,.24);
        shadow=max(shadow,stroke(p,_Keeper.xz,_Shoulders.xz+cast*.87,.27));
        shadow=max(shadow,stroke(p,_Ball.xz,_Ball.xz+cast*.1,.135)*saturate(1.15-.3*_Ball.y));
        color=lerp(color,half3(.025,.22,.195),.78*shadow);
        #ifndef UNITY_COLORSPACE_GAMMA
            color=GammaToLinearSpace(color);
        #endif
        return half4(color,1);
    }
    ENDCG
 }
}
}
