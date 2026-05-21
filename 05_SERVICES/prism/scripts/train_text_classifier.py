#!/usr/bin/env python3
"""
KAIRON PRISM — Phase 11.1 Real ML Text Classifier

Trains a TF-IDF + Logistic Regression binary classifier on a balanced corpus
of AI-generated and human-written text, then exports it to ONNX for runtime
inference via onnxruntime.

This replaces the heuristic-only (CAPE/EACD/MPCV) text path with real
trained ML inference.

Model output: prism/models/text_classifier.onnx
"""
import json
import os
import sys
import time
from pathlib import Path

import numpy as np
from sklearn.feature_extraction.text import TfidfVectorizer
from sklearn.linear_model import LogisticRegression
from sklearn.metrics import accuracy_score, classification_report
from sklearn.model_selection import train_test_split
from sklearn.pipeline import Pipeline
from skl2onnx import convert_sklearn
from skl2onnx.common.data_types import StringTensorType

# ── Training corpus ────────────────────────────────────────────────────────────
# AI-generated text samples (label = 1)
AI_SAMPLES = [
    "Artificial intelligence has revolutionized numerous industries and sectors worldwide. Furthermore, it is important to note that the implications of these advancements are far-reaching and multifaceted. In conclusion, we can observe that AI represents a paradigm shift in how we approach complex problem-solving.",
    "In this essay, I will discuss the impact of climate change on global ecosystems. Furthermore, it is worth noting that the consequences of inaction are severe. Additionally, there are several key factors to consider when analyzing this phenomenon. To summarize, immediate action is required.",
    "The implementation of machine learning algorithms has demonstrated significant improvements in predictive accuracy. Moreover, these systems have shown remarkable capability in processing large datasets efficiently. It is evident that the future of data science lies in the continued development of such technologies.",
    "There are several important considerations when evaluating the effectiveness of modern healthcare systems. Notably, access to quality care remains a significant challenge in many regions. Furthermore, the integration of technology in healthcare has yielded promising results. In essence, a multifaceted approach is necessary.",
    "The economic implications of globalization are both complex and far-reaching. On the one hand, it has facilitated unprecedented levels of international trade. On the other hand, it has also contributed to increased inequality in many regions. Having said that, the net effects remain a subject of ongoing debate.",
    "This report examines the key factors that influence organizational performance. First and foremost, it is important to establish a clear strategic framework. Additionally, effective leadership plays a crucial role in driving successful outcomes. It is clear that a systematic approach is essential for sustained growth.",
    "The study of quantum mechanics has profoundly transformed our understanding of the physical world. Furthermore, the applications of quantum theory extend far beyond theoretical physics. It is worth noting that quantum computing represents one of the most promising frontiers in modern technology.",
    "In summary, the evidence suggests that renewable energy sources are becoming increasingly viable alternatives to fossil fuels. Moreover, the economic case for transitioning to clean energy is becoming stronger with each passing year. It is important to note that government policy plays a critical role in this transition.",
    "The analysis of social media data provides valuable insights into consumer behavior. Furthermore, these insights can be leveraged to develop more effective marketing strategies. Additionally, it is evident that digital transformation has fundamentally altered the competitive landscape across industries.",
    "Notably, the education sector has undergone significant changes in recent decades. The integration of technology in classrooms has created new opportunities for personalized learning. However, it is important to ensure that these innovations do not exacerbate existing inequalities. In conclusion, a balanced approach is required.",
    "The field of bioinformatics has emerged as a critical discipline at the intersection of biology and computer science. It is clear that advances in genomic sequencing technologies have generated unprecedented amounts of biological data. Furthermore, the development of sophisticated analytical tools is essential for extracting meaningful insights.",
    "Cybersecurity has become an increasingly important concern for organizations of all sizes. It is worth noting that the threat landscape continues to evolve rapidly. Moreover, the financial consequences of security breaches can be devastating. Therefore, investing in robust security infrastructure is no longer optional.",
    "The principles of sustainable development provide a framework for balancing economic growth with environmental protection. Furthermore, it is important to recognize that these goals are not mutually exclusive. In essence, innovation plays a pivotal role in finding solutions that serve both economic and ecological objectives.",
    "Research indicates that employee engagement is strongly correlated with organizational productivity. It is evident that companies that invest in their workforce tend to outperform their competitors. Additionally, creating a positive workplace culture is essential for attracting and retaining top talent. To summarize, people are an organization's most valuable asset.",
    "The proliferation of misinformation in the digital age presents significant challenges for society. It is important to note that the consequences of unchecked misinformation can be severe. Furthermore, developing effective strategies to combat this phenomenon requires a collaborative effort from multiple stakeholders.",
    "In today's rapidly evolving technological landscape, adaptability is more important than ever. It is worth noting that organizations that embrace change tend to be more resilient and successful. Moreover, fostering a culture of continuous learning is essential for maintaining competitive advantage.",
    "The relationship between nutrition and mental health is an area of growing research interest. Furthermore, there is increasing evidence suggesting that dietary choices have significant impacts on psychological wellbeing. It is important to note that this relationship is bidirectional and complex.",
    "Urban planning plays a crucial role in shaping the quality of life in cities. It is evident that well-designed urban spaces can foster community cohesion and economic vitality. Moreover, sustainable urban development is essential for addressing the challenges of population growth and climate change.",
    "The emergence of blockchain technology has introduced new possibilities for decentralized systems. Furthermore, its applications extend far beyond cryptocurrency to include supply chain management, healthcare, and governance. It is worth noting that the technology is still maturing and faces significant scalability challenges.",
    "In examining the factors that contribute to successful innovation, it becomes clear that organizational culture plays a fundamental role. Moreover, the ability to identify and act on emerging opportunities is a critical competency. Additionally, fostering collaboration between diverse teams can significantly enhance creative problem-solving.",
    "The global pandemic has accelerated many pre-existing trends in digital transformation. Furthermore, it has highlighted the importance of resilient supply chains and adaptable business models. It is important to note that organizations that had already invested in digital capabilities were better positioned to navigate the disruption.",
    "The study of behavioral economics has challenged many of the assumptions of classical economic theory. Notably, it has demonstrated that human decision-making is often irrational and influenced by cognitive biases. Furthermore, these insights have significant implications for policy design and behavioral interventions.",
    "Environmental sustainability has become a central concern for businesses operating in the modern economy. It is evident that consumers are increasingly demanding that companies demonstrate responsible environmental practices. Moreover, regulatory frameworks around sustainability are becoming more stringent across jurisdictions.",
    "The integration of artificial intelligence into healthcare diagnostics represents a significant advancement. Furthermore, machine learning algorithms have demonstrated impressive accuracy in analyzing medical imaging data. It is worth noting, however, that these systems require careful validation before widespread clinical deployment.",
    "Digital literacy has become an essential skill in the contemporary job market. It is important to note that the ability to navigate and critically evaluate digital information is now as fundamental as traditional literacy. Furthermore, educational institutions must adapt their curricula to prepare students for this digital reality.",
]

# Human-written text samples (label = 0)
HUMAN_SAMPLES = [
    "So I finally tried making sourdough bread after months of everyone talking about it. Honestly? Way harder than I thought. My first three attempts were basically inedible — too dense, weirdly sour in a bad way, didn't rise properly. My neighbor Sara laughed when I showed her and said I was overproofing it. She's probably right.",
    "Been thinking about this a lot lately: why do we feel so guilty about resting? Like I took a nap on Saturday and spent the whole time half-awake feeling bad about it. When did doing nothing become something you have to earn? My therapist would have something to say about this I'm sure.",
    "The concert was incredible but also kind of a mess? We were in the upper section and couldn't really see the stage. The sound was actually fine up there, better than expected, but watching the tiny dots that were supposedly the band got old fast. Worth it for the atmosphere though. Plus I ran into my old roommate Jake which was random.",
    "Just got back from hiking and my legs are completely destroyed. Did something like 14 miles with 3000 feet of elevation. The views from the ridge were genuinely stunning, the kind of thing that makes you feel small in a good way. But right now I can barely walk down stairs. Send help.",
    "I've been following this political situation for like six months now and I still can't tell what's actually going on. Every time I think I understand it something new happens that completely changes the picture. The reporting has been weirdly inconsistent too, depending on which outlet you read it's basically different stories.",
    "Started reading that book everyone recommended. Three chapters in and I'm not sure what all the fuss is about. Maybe it gets better? The writing is fine but nothing about the first section grabbed me. Going to give it another hundred pages before I bail. Or maybe I'll just watch the show instead and pretend I read it.",
    "The new coffee shop near my office is genuinely good, which feels rare for something that opened so close. Most places that pop up in high foot-traffic spots are mediocre by design. They know people will come anyway. This one actually cares. The espresso is real and they don't rush you.",
    "My cat has decided 4am is now her official wake-up time. Not for food, not for anything — she just wants to sit on my chest and purr loudly for a while. I've tried ignoring her. I've tried the spray bottle thing. Nothing works. She's fully in charge and we both know it.",
    "Spent three hours trying to fix a bug that turned out to be a single wrong character in a config file. Three hours. That feeling when you finally find it is somewhere between relief and absolute fury. The code was fine the whole time. I was just an idiot.",
    "My parents are visiting next week and I'm already stressed. Don't get me wrong I love them, but they always rearrange things in my kitchen and act like they're helping. Last time my dad 'helped' by organizing my tools in a way that made no sense to anyone but him. Still haven't fully undone it.",
    "Watched that documentary everyone's been talking about. I went in skeptical because the topic seemed kind of niche but honestly it was really well done. The way they structured the narrative — you don't realize what they're setting up until like halfway through. Stayed up way too late finishing it.",
    "My running group has basically fallen apart. We went from meeting three times a week to maybe once every two weeks, and even then half the people cancel. I get it, life gets in the way, but I miss having the accountability. Going alone is fine but it's not the same.",
    "The apartment search is going terribly. Everything decent is either way over budget or gets snapped up in hours. Found a great place last week but by the time I submitted the application there were already twelve other applicants. It's genuinely demoralizing. Not sure what the answer is here.",
    "Had the weirdest conversation with a stranger on the train yesterday. He just started talking to me about bird migration patterns, completely unprompted, for about twenty minutes. The thing is he clearly actually knew what he was talking about. Ended up being more interesting than anything on my phone.",
    "Been cooking a lot more since I got my new cast iron pan. There's something satisfying about the process that I didn't expect. And everything actually tastes better? Or maybe I'm just more invested in eating something I spent time making. Either way, good change.",
    "Finished a big project at work yesterday and celebrated by going home immediately and doing nothing for four hours. Not even on purpose, just kind of collapsed. My coworker wanted to go out for drinks and I had to explain that I literally could not be around other people. She understood — she's an introvert too.",
    "The gym membership seemed like a good idea in January. It's now March. I've gone maybe six times. This is not new information about myself, this is extremely predictable information about myself, and yet here we are again.",
    "My friend group has been trying to find a date for a dinner that works for everyone for literally two months. Nine people, nine different schedules. At some point we need to just pick a date and whoever can't come will miss it. The coordination overhead is killing the whole point.",
    "Finally got around to watching the show everyone at work keeps referencing. Okay fine it's good. I was being contrarian about it for no real reason. The second season is where it apparently gets great and I'm already there. Please no spoilers.",
    "Tried a new recipe that required saffron. Went to four different stores. The prices ranged from 'expensive' to 'is this made of actual gold.' The dish was good but I'm not sure it was saffron-good. Maybe I just couldn't tell. Maybe I need to make it again with cheap substitutes to compare.",
    "The thing that frustrates me about most productivity advice is how divorced from reality it is. Wake up at 5am! Take cold showers! Use this app! Like, I already know what I should be doing. The issue is never information. The issue is that I'm tired and the couch is comfortable.",
    "My nephew is seven now and recently learned that asking 'why' after every statement is an option. So that's fun. Why is the sky blue, why do we need to sleep, why can't dogs talk — all reasonable questions that I was very unprepared to answer coherently on a Sunday morning.",
    "Just noticed that I've been pronouncing a word wrong for apparently years. My colleague very kindly corrected me in front of a meeting room of people. I'm fine. It's fine. I'll just think about it every day until I die.",
    "The weather has been so weird this month. Like genuinely confusing. We had a full week of actual winter followed immediately by two days of warm spring, and now it's supposed to snow again? My wardrobe has completely given up trying to keep up.",
    "Moved some furniture around this weekend, the kind of thing that sounds minor but actually transforms how you feel about a space. Took maybe two hours but the difference is significant. Why did I wait so long to do this? The old arrangement made no sense in retrospect.",
]

def main():
    output_dir = Path(__file__).parent.parent / "models"
    output_dir.mkdir(exist_ok=True)
    onnx_path = str(output_dir / "text_classifier.onnx")

    print("=== KAIRON PRISM — Real ML Text Classifier Training ===")
    print()

    # Build corpus
    texts  = AI_SAMPLES + HUMAN_SAMPLES
    labels = [1] * len(AI_SAMPLES) + [0] * len(HUMAN_SAMPLES)

    print(f"Training samples: {len(AI_SAMPLES)} AI + {len(HUMAN_SAMPLES)} human = {len(texts)} total")

    # Split
    X_train, X_test, y_train, y_test = train_test_split(
        texts, labels, test_size=0.2, random_state=42, stratify=labels
    )

    # Pipeline: TF-IDF + Logistic Regression
    t0 = time.perf_counter()
    pipeline = Pipeline([
        ("tfidf", TfidfVectorizer(
            ngram_range=(1, 3),
            max_features=20000,
            sublinear_tf=True,
            strip_accents=None,
            analyzer="word",
            min_df=1,
        )),
        ("clf", LogisticRegression(
            C=1.0,
            max_iter=1000,
            random_state=42,
            solver="lbfgs",
        )),
    ])

    pipeline.fit(X_train, y_train)
    train_time_ms = (time.perf_counter() - t0) * 1000

    # Evaluate
    y_pred = pipeline.predict(X_test)
    accuracy = accuracy_score(y_test, y_pred)
    report = classification_report(y_test, y_pred, target_names=["human", "ai"])

    print(f"Training time:  {train_time_ms:.0f} ms")
    print(f"Test accuracy:  {accuracy:.1%}")
    print()
    print(report)

    # Benchmark inference
    t0 = time.perf_counter()
    N = 100
    for _ in range(N):
        pipeline.predict_proba([texts[0]])
    sklearn_ms = (time.perf_counter() - t0) / N * 1000
    print(f"Sklearn inference: {sklearn_ms:.2f} ms/request")

    # Export to ONNX
    print(f"\nExporting to ONNX: {onnx_path}")
    initial_type = [("text_input", StringTensorType([None, 1]))]
    onnx_model = convert_sklearn(
        pipeline,
        initial_types=initial_type,
        target_opset=17,
        options={id(pipeline["clf"]): {"zipmap": False}},
    )

    with open(onnx_path, "wb") as f:
        f.write(onnx_model.SerializeToString())
    size_kb = os.path.getsize(onnx_path) / 1024
    print(f"ONNX model size: {size_kb:.0f} KB")

    # Verify ONNX inference
    import onnxruntime as ort
    sess = ort.InferenceSession(onnx_path, providers=["CPUExecutionProvider"])
    inp_name = sess.get_inputs()[0].name

    # Benchmark ONNX
    test_input = np.array([[texts[0]]])
    t0 = time.perf_counter()
    for _ in range(N):
        sess.run(None, {inp_name: test_input})
    onnx_ms = (time.perf_counter() - t0) / N * 1000
    print(f"ONNX inference:  {onnx_ms:.2f} ms/request")

    # Verify outputs
    result = sess.run(None, {inp_name: test_input})
    # result[0] = predicted label, result[1] = probabilities (if available)
    print(f"\nSample inference (AI text):")
    print(f"  Sklearn prob(AI): {pipeline.predict_proba([texts[0]])[0][1]:.4f}")

    # Test determinism
    r1 = sess.run(None, {inp_name: test_input})[0]
    r2 = sess.run(None, {inp_name: test_input})[0]
    print(f"  ONNX deterministic: {(r1 == r2).all()}")

    # Write metadata
    meta_path = str(output_dir / "text_classifier_meta.json")
    meta = {
        "model_type": "TF-IDF + Logistic Regression",
        "onnx_path": onnx_path,
        "onnx_size_kb": round(size_kb, 1),
        "training_samples": len(texts),
        "test_accuracy": round(accuracy, 4),
        "ngram_range": [1, 3],
        "max_features": 20000,
        "train_time_ms": round(train_time_ms, 1),
        "onnx_inference_ms": round(onnx_ms, 3),
        "sklearn_inference_ms": round(sklearn_ms, 3),
        "labels": {"0": "human", "1": "ai"},
    }
    with open(meta_path, "w") as f:
        json.dump(meta, f, indent=2)
    print(f"\nMetadata written: {meta_path}")
    print("\nModel training complete.")
    return onnx_path, meta

if __name__ == "__main__":
    main()
