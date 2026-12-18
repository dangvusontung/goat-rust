Shader "GOAT/Poster" {
SubShader {
    Tags { "RenderType"="Opaque" }
    Pass {
        Cull Off
        CGPROGRAM
        #pragma vertex vert
        #pragma fragment frag
        #include "UnityCG.cginc"
        struct Out { float4 pos:SV_POSITION; float3 normal:TEXCOORD0; half3 dye:COLOR; };
        Out vert(appdata_full v){
            Out o;
            o.pos=UnityObjectToClipPos(v.vertex);
            o.normal=UnityObjectToWorldNormal(v.normal);
            o.dye=v.color.rgb;
            return o;
        }
        half4 frag(Out i):SV_Target{
            half n=dot(normalize(i.normal),normalize(float3(-.7,.64,.18)));
            half dots=step(.79,sin(i.pos.x*1.55)*sin(i.pos.y*1.55));
            half3 ink=half3(.018,.105,.128);
            half3 dye=lerp(ink,i.dye,.44+.55*step(-.08,n));
            dye=lerp(dye,half3(1,.9,.59),.21*step(.83,n));
            dye*=1-.18*dots;
            #ifndef UNITY_COLORSPACE_GAMMA
                dye=GammaToLinearSpace(dye);
            #endif
            return half4(dye,1);
        }
        ENDCG
    }
}
}
