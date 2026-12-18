Shader "GOAT/PosterBall" {
    Properties { _MainTex ("Printed panels", 2D) = "white" {} }
    SubShader {
        Tags { "RenderType"="Opaque" }
        Pass {
            CGPROGRAM
            #pragma vertex vert
            #pragma fragment frag
            #pragma target 3.0
            #include "UnityCG.cginc"
            sampler2D _MainTex;
            struct BallVertex {
                float4 pos:SV_POSITION;
                float2 uv:TEXCOORD0;
                half3 normal:TEXCOORD1;
                float3 view:TEXCOORD2;
            };
            BallVertex vert(appdata_base v){
                BallVertex o;
                o.pos=UnityObjectToClipPos(v.vertex);
                o.uv=v.texcoord.xy;
                o.normal=UnityObjectToWorldNormal(v.normal);
                o.view=WorldSpaceViewDir(v.vertex);
                return o;
            }
            half4 frag(BallVertex i):SV_Target{
                half3 n=normalize(i.normal);
                half facing=saturate(dot(n,normalize(i.view)));
                half lit=dot(n,half3(-.48,.74,-.47));
                half light=.76+.14*lit+.15*smoothstep(-.12,-.01,lit);
                // A fine ink edge at close range, fading below one pixel.
                half width=max(.035h,fwidth(facing));
                half rim=smoothstep(.18-width,.18+width,facing);
                half3 dye=tex2D(_MainTex,i.uv).rgb;
                half3 edge=half3(.024,.176,.212);
                #ifndef UNITY_COLORSPACE_GAMMA
                    light*=light;
                    edge=GammaToLinearSpace(edge);
                #endif
                return half4(lerp(edge,dye*light,rim),1);
            }
            ENDCG
        }
        UsePass "Legacy Shaders/VertexLit/SHADOWCASTER"
    }
}
