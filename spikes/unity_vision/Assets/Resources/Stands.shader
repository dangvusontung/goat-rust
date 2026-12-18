Shader "GOAT/Stands" {
    SubShader {
        Tags { "RenderType"="Opaque" }
        Pass {
            Cull Off
            CGPROGRAM
            #pragma vertex vert
            #pragma fragment frag
            #include "UnityCG.cginc"
            struct Print { float4 pos:SV_POSITION; half3 dye:COLOR; };
            Print vert(float4 vertex:POSITION, half4 dye:COLOR){
                Print o;
                o.pos=UnityObjectToClipPos(vertex);
                o.dye=dye.rgb;
                return o;
            }
            half4 frag(Print i):SV_Target{
                float2 p=frac(float2(i.pos.x+i.pos.y,i.pos.x-i.pos.y)*.2)-.5;
                half3 c=i.dye*(1-.12*step(dot(p,p),.055));
                #ifndef UNITY_COLORSPACE_GAMMA
                    c=GammaToLinearSpace(c);
                #endif
                return half4(c,1);
            }
            ENDCG
        }
    }
}
