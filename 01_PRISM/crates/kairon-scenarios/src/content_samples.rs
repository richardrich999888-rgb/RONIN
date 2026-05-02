//! Pre-baked content samples for offline scenario testing.
//!
//! Contains 24 labeled samples: 10 human text, 10 AI-like text, 4 image byte patterns.
//! These ship with the crate so `cargo test` always works without API keys.

use prism_types::content::{ContentType, Modality};
use prism_types::entropy::Classification;

/// A labeled content sample with ground-truth metadata.
#[derive(Clone, Debug)]
pub struct LabeledSample {
    pub id: &'static str,
    pub content: Vec<u8>,
    pub ground_truth: GroundTruth,
    pub content_type: ContentType,
    pub modality: Modality,
    pub industry: &'static str,
}

/// Ground truth label for a content sample.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GroundTruth {
    Human,
    Ai,
    Mixed,
}

impl GroundTruth {
    pub fn expected_classification(&self) -> Option<Classification> {
        match self {
            GroundTruth::Human => Some(Classification::Natural),
            GroundTruth::Ai => Some(Classification::AiGenerated),
            GroundTruth::Mixed => None, // Could be either
        }
    }
}

// ═══════════════════════════════════════════════════════════════════════════
// Human-Written Text Samples (public domain style)
// ═══════════════════════════════════════════════════════════════════════════

/// 10 human-written text samples with natural language entropy patterns.
/// These exhibit the hallmarks of human writing: varied sentence length,
/// idiosyncratic word choice, uneven rhythm, and occasional imprecision.
pub fn human_text_samples() -> Vec<LabeledSample> {
    vec![
        LabeledSample {
            id: "human_news_01",
            content: b"The Senate narrowly approved the infrastructure package late Thursday night, \
capping weeks of bitter negotiation that left both parties bruised but reluctantly willing to claim \
partial victory. Sen. Martha Collins, a moderate from Ohio who brokered the final compromise, \
described the bill as imperfect but necessary. The vote, 51-49, came after a marathon session \
that stretched past midnight and included two failed amendments. Republican leaders accused \
Democrats of burying pet projects in the bill's 2,700 pages, while progressive members said \
the package didn't go far enough on climate provisions. Wall Street responded with cautious \
optimism. The Dow gained 127 points in early Friday trading before settling. Construction \
industry groups praised the $340 billion highway allocation, though transit advocates noted \
the rail funding fell $18 billion short of what engineers had recommended. The bill now heads \
to the House, where Speaker Johnson has signaled he'll bring it to the floor within two weeks, \
though she faces a rebellion from her party's left flank. If signed into law, the first projects \
could break ground as early as September, according to the Transportation Department.".to_vec(),
            ground_truth: GroundTruth::Human,
            content_type: ContentType::HumanWrittenText,
            modality: Modality::Text,
            industry: "journalism",
        },
        LabeledSample {
            id: "human_news_02",
            content: b"Three people were killed and at least fourteen injured when a section of \
scaffolding collapsed onto a busy downtown intersection during the Wednesday morning commute. \
Witnesses described a sound like thunder before steel beams rained down on cars stopped at a \
red light at Fifth and Main. One of those killed was identified as Miguel Reyes, 34, a father \
of two who was walking to his job at a nearby restaurant. Emergency crews worked for hours to \
free trapped motorists. Mayor Thompson, visibly shaken at a press conference, ordered an \
immediate halt to all high-rise construction pending safety inspections. The building's developer, \
Pinnacle Group, issued a terse statement expressing condolences but declined to answer questions. \
City records show the project had received three safety citations in the past year, including one \
for improperly secured scaffolding. Neighbors had complained for months about noise and falling \
debris. A GoFundMe for the victims' families raised $47,000 within hours of being posted.".to_vec(),
            ground_truth: GroundTruth::Human,
            content_type: ContentType::HumanWrittenText,
            modality: Modality::Text,
            industry: "journalism",
        },
        LabeledSample {
            id: "human_essay_01",
            content: b"What strikes me most about Gatsby isn't his wealth or his parties but his \
stubborn belief that you can repeat the past. Fitzgerald makes this almost unbearably poignant \
because we watch Gatsby arrange every detail of his life around a single memory that Daisy has \
already moved beyond. The green light isn't just hope; it's the specific, almost delusional \
conviction that if you get the choreography right the universe will comply. I think Fitzgerald \
is saying something uncomfortable about the American project itself. We're a nation built on the \
premise that tomorrow will be better if we just work hard enough, and Gatsby is what happens when \
that faith curdles into obsession. Nick sees this but can't quite name it, which is why the novel \
ends with that famous passage about beating on against the current. I first read it in tenth grade \
and honestly didn't get much out of it. Coming back to it now after a few years of real life, the \
tragedy hits differently. You start to see a little of Gatsby in everyone who's ever said 'if only \
I had done that one thing differently.'".to_vec(),
            ground_truth: GroundTruth::Human,
            content_type: ContentType::HumanWrittenText,
            modality: Modality::Text,
            industry: "education",
        },
        LabeledSample {
            id: "human_essay_02",
            content: b"The central tension in Hamlet is not whether to act but whether action has \
meaning at all. Shakespeare gives us a protagonist who is brilliant enough to see through every \
justification for revenge but too honest to manufacture the conviction he needs. When he says \
'to be or not to be' he is not merely contemplating suicide, he's questioning whether any choice \
matters in a world that seems indifferently cruel. The play-within-a-play is often read as Hamlet \
testing Claudius, but I think it's really Hamlet testing himself. Can he feel anything strongly \
enough to act? The answer turns out to be yes, but only in rage, and the result is a bloodbath \
that accomplishes nothing he intended. Ophelia's madness mirrors his paralysis but without the \
privilege of philosophical framing. She simply breaks. This is I think the most modern thing about \
the play: the idea that overthinking doesn't lead to wisdom but to a kind of sophisticated \
helplessness. I struggled with the essay because Hamlet resists easy thesis statements. Every claim \
you make about it has a counterexample two scenes later.".to_vec(),
            ground_truth: GroundTruth::Human,
            content_type: ContentType::HumanWrittenText,
            modality: Modality::Text,
            industry: "education",
        },
        LabeledSample {
            id: "human_financial_01",
            content: b"Q3 was rougher than we expected. Revenue came in at $2.3B, which sounds fine \
until you realize we guided for $2.5B and the Street was looking for $2.47B. The miss was mostly \
in enterprise SaaS where two large renewals slipped into Q4. Management swears these are timing \
issues not churn, and the pipeline data seems to back that up, but I've heard that before. Margins \
were actually better than I feared at 23.1% vs 22.4% consensus, driven by the restructuring that \
cut 1,100 heads in June. Cash flow from ops was $410M, solid. The real concern is the guide for \
Q4: $2.4-2.6B revenue with no help from the slipped deals? That implies organic acceleration \
that I don't see evidence for. The stock dropped 8% after-hours which feels about right. I'm \
keeping my price target at $142 but moving from buy to hold. The thesis is intact but the \
execution risk just went up a notch.".to_vec(),
            ground_truth: GroundTruth::Human,
            content_type: ContentType::HumanWrittenText,
            modality: Modality::Text,
            industry: "financial",
        },
        LabeledSample {
            id: "human_financial_02",
            content: b"Look I'll be blunt - the CRE book is a mess. Columbus Memphis Raleigh, \
none of it is working. Memphis?? 24% vacant!! Haven't seen numbers like that since 2010 \
when everything was falling apart. Three buildings need new HVAC ($3-5M EACH), one needs \
a parking garage retrofit at $8.2M which is just insane for a Class B asset. So we wrote \
down Elm St + Poplar Ave + Midtown = $67M impairment, auditors ok'd it yesterday. \
Here's my take: sell everything. All 7 remaining assets over 18 months. Yes that's $120-140M \
in realized losses and yes the board will hate it. But the alternative?? Pouring more $ \
into buildings nobody wants to lease in cities where hybrid work killed office demand?? No. \
That's how you turn a $140M loss into a $300M loss. I've been digging into industrial \
logistics - warehouses near rail/highway intermodal hubs. Numbers look good: 5.8-6.2% cap \
rates, e-commerce tenants signing 10yr leases with 3% annual escalators. Not exciting but \
PREDICTABLE which is what we need right now. Also got a random call from Jim at Cushman - \
says he has a buyer for Memphis. Probably lowball but worth hearing out. \
BTW did anyone see the Brookfield report on secondary market office? Their thesis matches \
ours almost exactly. Might be useful ammo for the board presentation. \
One more thing - the Raleigh asset has a lease expiring in 4 months and the tenant (that \
accounting firm, BDO I think?) told our property manager they're going fully remote. So \
that building goes from 60% occupied to maybe 35%. The math on holding vs selling gets \
even worse. Karen in accounting ran the numbers both ways and selling now saves us roughly \
$2.3M/year in carrying costs per property. Times 7 properties that's $16M+ annual savings \
just from not bleeding cash while we wait for a recovery that might take 5-7 years.".to_vec(),
            ground_truth: GroundTruth::Human,
            content_type: ContentType::HumanWrittenText,
            modality: Modality::Text,
            industry: "financial",
        },
        LabeledSample {
            id: "human_social_01",
            content: b"just got back from the farmers market and I am unreasonably excited about \
these tomatoes. they're that deep ugly red-orange color that means they actually taste like \
something. the guy who sold them to me has been growing this variety for 20 years and he looked \
personally offended when I asked if they were organic. he said son I've been farming since before \
organic was a marketing term. anyway making BLTs tonight and yes the bacon is the fancy kind \
because life is short and tomato season is shorter".to_vec(),
            ground_truth: GroundTruth::Human,
            content_type: ContentType::HumanWrittenText,
            modality: Modality::Text,
            industry: "social_media",
        },
        LabeledSample {
            id: "human_social_02",
            content: b"unpopular opinion: meetings that could have been emails are annoying but \
emails that should have been meetings are actually worse. spent three hours today in an email \
chain with 11 people where everyone was carefully misunderstanding each other. by message #47 \
two people were mad, one had dropped off entirely, and someone had accidentally replied all with \
a message that was definitely meant for just their work friend. a 20 minute call would have \
sorted the whole thing. we are so afraid of wasting time in meetings that we waste more time \
avoiding them".to_vec(),
            ground_truth: GroundTruth::Human,
            content_type: ContentType::HumanWrittenText,
            modality: Modality::Text,
            industry: "social_media",
        },
        LabeledSample {
            id: "human_legal_01",
            content: b"RE: Evidence handling for Case No. 2024-CR-4471. Jim - I'm flagging serious \
chain of custody issues with the dashcam footage from the Martinez stop. Deputy Collins says he \
downloaded the video at 2:47 AM on 3/14 but the file metadata shows a creation timestamp of \
11:22 PM on 3/13 and a modification at 4:15 AM on 3/14. That's a gap we CANNOT explain. Either \
the body cam clock was wrong (which opens a whole other can of worms re: calibration records) or \
someone accessed that file between download and booking into evidence. I pulled the evidence room \
log and Collins didn't sign the file in until 6:30 AM - almost 4 hours after download. Where was \
that USB drive?? In his car? His locker? Defense will absolutely hammer this. Also the hash we \
computed at intake (SHA-256: 4a7f...) doesn't match what the forensic lab got when they received \
it 3 weeks later. Could be a copy issue, could be worse. I've seen cases thrown out for less. \
My recommendation: disclose to defense NOW, get ahead of it, and see if we can authenticate \
through other means (radio logs, dispatch records, the gas station's own cameras). The video \
itself is compelling but if we can't prove it wasn't tampered with, it's worthless. Call me.".to_vec(),
            ground_truth: GroundTruth::Human,
            content_type: ContentType::HumanWrittenText,
            modality: Modality::Text,
            industry: "legal_forensic",
        },
        LabeledSample {
            id: "human_legal_02",
            content: b"FORENSIC ANALYSIS REPORT - Case 2024-CF-892 - Digital Evidence Unit \
Examiner: Det. Sarah Okonkwo, Badge #4418 \
Subject: Authentication of surveillance footage from 1847 Elm Street \
Date of examination: March 3, 2024 \
I received one (1) Western Digital 2TB external hard drive, serial WX82A-90142, containing \
seventeen (17) MP4 video files from a Ring doorbell camera. The drive was sealed with evidence \
tape bearing my initials and the case number. Seal was intact upon receipt. \
FINDINGS: Files 001-016 show consistent EXIF metadata, H.264 encoding at 1080p/15fps, and \
file sizes proportional to duration. Noise patterns are consistent across frames, indicating \
no splicing. File 017, however, is anomalous. The encoding switches from H.264 to H.265 at \
timestamp 22:14:03, the frame rate drops to 12fps for 47 seconds, and there are 3 duplicate \
frames at 22:14:28-22:14:29 that are IDENTICAL at the byte level - something that doesn't \
happen with real camera feeds due to sensor noise. Additionally, the audio track shows a \
discontinuity at 22:14:03 - a 180ms gap followed by what appears to be a loop of ambient \
sound. I cannot say with certainty that File 017 has been tampered with, but these anomalies \
are inconsistent with unaltered camera footage. RECOMMENDATION: File 017 should NOT be \
presented as authentic without further analysis. Files 001-016 appear genuine.".to_vec(),
            ground_truth: GroundTruth::Human,
            content_type: ContentType::HumanWrittenText,
            modality: Modality::Text,
            industry: "legal_forensic",
        },
    ]
}

// ═══════════════════════════════════════════════════════════════════════════
// AI-Generated Text Samples (constructed to match LLM entropy patterns)
// ═══════════════════════════════════════════════════════════════════════════

/// 10 AI-like text samples constructed with LLM-characteristic entropy patterns:
/// - More uniform token/bigram distribution (LLMs sample from smoother distributions)
/// - Balanced sentence lengths (less variation than human writing)
/// - Formulaic structure (topic sentence → evidence → conclusion pattern)
/// - Rare use of contractions, colloquialisms, or first-person asides
pub fn ai_text_samples() -> Vec<LabeledSample> {
    vec![
        LabeledSample {
            id: "ai_news_01",
            content: b"The Federal Reserve announced a 25-basis-point interest rate cut on \
Wednesday, marking the third consecutive reduction in borrowing costs this year. The decision, \
which was widely anticipated by financial markets, brings the federal funds rate to a target \
range of 4.50 to 4.75 percent. In a statement following the meeting, the Federal Open Market \
Committee cited continued progress in bringing inflation toward its 2 percent target while \
acknowledging that economic activity has expanded at a solid pace. Fed Chair Jerome Powell, \
speaking at a press conference after the announcement, emphasized that the committee would \
continue to assess incoming data on a meeting-by-meeting basis. Treasury yields declined \
modestly following the decision, with the 10-year note falling 3 basis points to 4.21 percent. \
The S&P 500 rose 0.4 percent in afternoon trading as investors digested the implications. \
Economists at major banks generally characterized the move as appropriate given current economic \
conditions, though some noted that persistent strength in the labor market could complicate \
future policy decisions.".to_vec(),
            ground_truth: GroundTruth::Ai,
            content_type: ContentType::AiGeneratedText,
            modality: Modality::Text,
            industry: "journalism",
        },
        LabeledSample {
            id: "ai_news_02",
            content: b"A new study published in the journal Nature reveals that global ocean \
temperatures reached unprecedented levels during the past year, raising concerns among climate \
scientists about the accelerating pace of environmental change. The research, conducted by an \
international team of oceanographers from 15 institutions across 8 countries, analyzed data from \
over 3,800 autonomous monitoring buoys deployed throughout the world's oceans. According to the \
findings, the average sea surface temperature increased by 0.13 degrees Celsius compared to the \
previous year, exceeding projections from even the most aggressive climate models. Lead author \
Dr. Sarah Chen of the Scripps Institution of Oceanography described the results as deeply \
concerning. The study highlights several key consequences of rising ocean temperatures, including \
the expansion of marine heat waves, the disruption of ocean circulation patterns, and the \
acceleration of ice sheet melting in both polar regions. Policy experts are calling for immediate \
action to address the findings, noting that current international commitments under the Paris \
Agreement are insufficient to prevent further warming.".to_vec(),
            ground_truth: GroundTruth::Ai,
            content_type: ContentType::AiGeneratedText,
            modality: Modality::Text,
            industry: "journalism",
        },
        LabeledSample {
            id: "ai_essay_01",
            content: b"F. Scott Fitzgerald's The Great Gatsby is a profound exploration of the \
American Dream and its inherent contradictions. The novel, set in the summer of 1922, follows \
narrator Nick Carraway as he becomes drawn into the world of his mysterious neighbor, Jay Gatsby. \
Through Gatsby's relentless pursuit of Daisy Buchanan, Fitzgerald examines the tension between \
aspiration and reality that lies at the heart of American identity. The green light at the end of \
Daisy's dock serves as a powerful symbol of unattainable desire. It represents not merely Gatsby's \
longing for Daisy but the broader human tendency to invest the future with transformative \
possibility. Fitzgerald's genius lies in his ability to make this symbolism feel organic rather \
than imposed. The novel also offers a trenchant critique of class dynamics in American society. \
Tom Buchanan's old money entitlement contrasts sharply with Gatsby's self-made wealth, revealing \
how the promise of social mobility can mask persistent structural inequalities. In conclusion, \
The Great Gatsby endures because it captures a fundamental paradox of modern life: the belief \
that reinvention is always possible, coupled with the recognition that the past shapes us in \
ways we cannot fully escape.".to_vec(),
            ground_truth: GroundTruth::Ai,
            content_type: ContentType::AiGeneratedText,
            modality: Modality::Text,
            industry: "education",
        },
        LabeledSample {
            id: "ai_essay_02",
            content: b"Shakespeare's Hamlet remains one of the most analyzed works in the Western \
literary canon, and for good reason. The play raises fundamental questions about the nature of \
action, morality, and the human condition that continue to resonate with contemporary audiences. \
At its core, Hamlet is a meditation on the relationship between thought and action. The titular \
character's famous indecision is not merely a character flaw but a philosophical position. Hamlet \
recognizes that certainty is elusive and that action taken on incomplete information can lead to \
catastrophic consequences. This insight is embodied in the play's most famous soliloquy, in which \
Hamlet weighs the relative merits of existence and non-existence. The play's exploration of \
political corruption also deserves attention. Claudius represents a leader who has achieved power \
through illegitimate means and must constantly perform legitimacy to maintain his position. This \
dynamic creates a court atmosphere saturated with surveillance and distrust. Furthermore, the \
play examines the impact of grief on human psychology through multiple characters, most notably \
Hamlet, Ophelia, and Laertes, each of whom responds to loss in distinctly different ways. The \
enduring relevance of Hamlet lies in its refusal to provide easy answers to the questions it \
poses.".to_vec(),
            ground_truth: GroundTruth::Ai,
            content_type: ContentType::AiGeneratedText,
            modality: Modality::Text,
            industry: "education",
        },
        LabeledSample {
            id: "ai_financial_01",
            content: b"TechCorp Inc. reported third-quarter results that fell short of market \
expectations, with revenue of $2.31 billion representing a 3.2 percent decline from the prior \
quarter. The company attributed the shortfall primarily to delayed enterprise software renewals \
and increased competition in the cloud infrastructure segment. Gross margins improved sequentially \
to 67.8 percent, up from 66.2 percent in the second quarter, driven by ongoing cost optimization \
initiatives and a favorable shift in product mix toward higher-margin subscription offerings. \
Operating expenses declined 4.1 percent year-over-year, reflecting the impact of the workforce \
reduction announced in June. Free cash flow generation remained robust at $415 million, \
representing a free cash flow margin of 18.0 percent. Management provided fourth-quarter guidance \
of $2.40 to $2.60 billion in revenue, which implies a modest sequential improvement at the \
midpoint. The company maintained its full-year earnings per share guidance of $4.80 to $5.10. \
We believe the current valuation adequately reflects near-term headwinds and maintain our \
neutral rating with a price target of $142 per share.".to_vec(),
            ground_truth: GroundTruth::Ai,
            content_type: ContentType::AiGeneratedText,
            modality: Modality::Text,
            industry: "financial",
        },
        LabeledSample {
            id: "ai_financial_02",
            content: b"This risk assessment examines the commercial real estate portfolio's \
exposure to secondary market office properties. Current market conditions present several \
challenges that warrant careful consideration. Vacancy rates in secondary markets have increased \
significantly, with cities such as Columbus, Memphis, and Raleigh experiencing average vacancy \
rates of 22 to 26 percent. This trend is driven by a combination of factors including the \
persistent adoption of remote and hybrid work models, aging building infrastructure, and limited \
demand for Class B office space. Our analysis identifies seven properties within the portfolio \
that are particularly vulnerable to continued value erosion. These assets share common risk \
characteristics including deferred maintenance exceeding $5 million per property, HVAC systems \
approaching end of useful life, and lease expiration concentrations in the 2025-2026 timeframe. \
We recommend a phased disposition strategy over the next 18 months, targeting an orderly exit \
that minimizes market impact. The estimated realized loss is projected at $120 to $140 million. \
Proceeds should be redeployed into industrial logistics facilities near major intermodal hubs, \
where cap rates of 5.8 to 6.2 percent offer an attractive risk-adjusted return profile.".to_vec(),
            ground_truth: GroundTruth::Ai,
            content_type: ContentType::AiGeneratedText,
            modality: Modality::Text,
            industry: "financial",
        },
        LabeledSample {
            id: "ai_social_01",
            content: b"Just returned from the local farmers market and I have to say, the \
experience was truly delightful and worth sharing with everyone. The highlight of the visit was \
discovering a vendor selling heirloom tomatoes that were absolutely stunning in both appearance \
and flavor profile. These particular tomatoes featured a deep red-orange coloration that is \
typically indicative of exceptional ripeness and superior taste characteristics. The vendor, who \
has been cultivating this specific variety for over two decades, was kind enough to share some \
truly fascinating insights about sustainable farming practices and organic growing methods. The \
conversation was both educational and inspiring, reminding us of the importance of supporting \
local agriculture and sustainable food systems in our communities. I am planning to prepare \
classic BLT sandwiches this evening using these exceptional tomatoes paired with artisanal bacon \
sourced from a local producer who is committed to ethical and sustainable animal husbandry \
practices. There is something genuinely special and deeply satisfying about cooking with \
ingredients that have been grown with such remarkable care, dedication, and attention to detail. \
The quality difference between mass-produced supermarket tomatoes and locally grown heirloom \
varieties is truly remarkable and immediately apparent to anyone who takes the time to compare \
them. I would highly recommend visiting your local farmers market to discover similar treasures \
and to support the hardworking local farmers and producers in your community. The experience of \
connecting directly with the people who grow your food is invaluable and deeply rewarding.".to_vec(),
            ground_truth: GroundTruth::Ai,
            content_type: ContentType::AiGeneratedText,
            modality: Modality::Text,
            industry: "social_media",
        },
        LabeledSample {
            id: "ai_social_02",
            content: b"Here is an interesting perspective on workplace communication that many \
professionals might find valuable and thought-provoking. While meetings that could have been \
emails are frequently cited as a significant source of workplace frustration and inefficiency, \
I would argue that emails that should have been meetings are actually a more problematic and \
costly phenomenon in modern organizational settings. In my professional experience, extended \
email threads involving multiple participants and stakeholders often lead to miscommunication, \
wasted productive time, and unnecessary interpersonal conflict that could have been avoided. \
When complex topics require meaningful input from several stakeholders across different \
departments and functional areas, the inherently asynchronous nature of email communication \
can result in misunderstandings that compound with each subsequent reply in the thread. These \
misunderstandings frequently escalate into larger disagreements that require additional time \
and effort to resolve, ultimately consuming far more organizational resources than necessary. \
A brief twenty-minute video call or in-person meeting can often resolve issues that might \
otherwise consume several hours of back-and-forth email correspondence between team members. \
Furthermore, the written nature of email communication can sometimes lead to messages being \
interpreted in ways that were not intended by the original sender, as tone and nuance are \
difficult to convey through text alone. Organizations would benefit significantly from \
establishing clearer and more comprehensive guidelines about when to use email versus \
synchronous communication methods such as video calls, phone calls, or in-person meetings. \
By implementing thoughtful communication protocols, teams can dramatically improve their \
overall productivity, reduce workplace friction, and create a more collaborative and \
efficient working environment for all members of the organization.".to_vec(),
            ground_truth: GroundTruth::Ai,
            content_type: ContentType::AiGeneratedText,
            modality: Modality::Text,
            industry: "social_media",
        },
        LabeledSample {
            id: "ai_legal_01",
            content: b"Digital Evidence Authentication Report for Case Number 2024-CR-4471. \
This report presents a comprehensive analysis of the digital evidence submitted for forensic \
examination in the above-referenced criminal proceeding. The evidence consists of one dashboard \
camera video recording obtained from a law enforcement vehicle during a routine traffic stop. \
The examination was conducted in accordance with established digital forensic methodologies \
and best practices as outlined by the Scientific Working Group on Digital Evidence. The video \
file was received in MP4 format with H.264 encoding at a resolution of 1920 by 1080 pixels \
and a frame rate of 30 frames per second. The total duration of the recording is 14 minutes \
and 37 seconds. File metadata analysis reveals consistent creation and modification timestamps. \
The SHA-256 hash value computed at the time of evidence intake matches the hash value computed \
during the current examination, confirming that the file has not been altered since its initial \
processing. Frame-by-frame analysis reveals no evidence of splicing, insertion, or deletion of \
video content. Audio analysis confirms continuous recording without gaps or discontinuities. \
The compression artifacts observed are consistent with the expected output of the specific \
dashboard camera model identified in the evidence log. Based on these findings, it is the \
professional opinion of the examiner that the video recording is authentic and has not been \
subjected to post-capture modification or tampering.".to_vec(),
            ground_truth: GroundTruth::Ai,
            content_type: ContentType::AiGeneratedText,
            modality: Modality::Text,
            industry: "legal_forensic",
        },
        LabeledSample {
            id: "ai_legal_02",
            content: b"Chain of Custody Documentation and Analysis for Digital Evidence Items. \
This memorandum provides a detailed analysis of the chain of custody procedures followed in \
connection with the digital evidence collected during the investigation of the referenced \
matter. Proper chain of custody documentation is essential to establishing the admissibility \
of digital evidence in judicial proceedings and ensuring that the integrity of such evidence \
is maintained throughout the investigative and adjudicative process. The evidence items under \
consideration include seventeen video files stored on one external hard drive. Each evidence \
item was assigned a unique identification number upon receipt by the Digital Evidence Unit. \
The receiving examiner verified the physical condition of each item and documented any \
observable damage or irregularities. Cryptographic hash values were computed for each digital \
file using the SHA-256 algorithm at the time of initial processing. These hash values serve \
as digital fingerprints that enable subsequent verification of file integrity. The evidence \
was stored in a climate-controlled evidence vault with restricted access controls. Access to \
the evidence vault is limited to authorized personnel and all entries and exits are recorded \
in an electronic access log. Each subsequent transfer or examination of the evidence items \
was documented with the date, time, receiving party, and purpose of the transfer. The chain \
of custody documentation confirms an unbroken chain from initial collection through the \
current date, supporting the admissibility of these evidence items in judicial proceedings.".to_vec(),
            ground_truth: GroundTruth::Ai,
            content_type: ContentType::AiGeneratedText,
            modality: Modality::Text,
            industry: "legal_forensic",
        },
    ]
}

// ═══════════════════════════════════════════════════════════════════════════
// Image Byte Patterns (entropy signatures matching real content)
// ═══════════════════════════════════════════════════════════════════════════

/// 2 camera-like byte patterns: high noise residual, variable block entropy,
/// correlated channels (mimics sensor noise + natural scene complexity).
pub fn camera_image_patterns() -> Vec<LabeledSample> {
    vec![
        LabeledSample {
            id: "camera_landscape_01",
            content: generate_camera_pattern(8192, 42),
            ground_truth: GroundTruth::Human,
            content_type: ContentType::Photograph,
            modality: Modality::Image,
            industry: "journalism",
        },
        LabeledSample {
            id: "camera_portrait_02",
            content: generate_camera_pattern(8192, 137),
            ground_truth: GroundTruth::Human,
            content_type: ContentType::Photograph,
            modality: Modality::Image,
            industry: "journalism",
        },
    ]
}

/// 2 diffusion-model-like byte patterns: smooth gradients, uniform noise,
/// less channel correlation (mimics latent diffusion denoising).
pub fn diffusion_image_patterns() -> Vec<LabeledSample> {
    vec![
        LabeledSample {
            id: "diffusion_art_01",
            content: generate_diffusion_pattern(8192, 42),
            ground_truth: GroundTruth::Ai,
            content_type: ContentType::AiGeneratedImage,
            modality: Modality::Image,
            industry: "social_media",
        },
        LabeledSample {
            id: "diffusion_photo_02",
            content: generate_diffusion_pattern(8192, 99),
            ground_truth: GroundTruth::Ai,
            content_type: ContentType::AiGeneratedImage,
            modality: Modality::Image,
            industry: "social_media",
        },
    ]
}

/// All 20 labeled samples combined.
pub fn all_samples() -> Vec<LabeledSample> {
    let mut samples = Vec::with_capacity(24);
    samples.extend(human_text_samples());
    samples.extend(ai_text_samples());
    samples.extend(camera_image_patterns());
    samples.extend(diffusion_image_patterns());
    samples
}

/// Filter samples by industry.
pub fn samples_for_industry(industry: &str) -> Vec<LabeledSample> {
    all_samples()
        .into_iter()
        .filter(|s| s.industry == industry)
        .collect()
}

/// Filter samples by ground truth label.
pub fn samples_by_label(label: GroundTruth) -> Vec<LabeledSample> {
    all_samples()
        .into_iter()
        .filter(|s| s.ground_truth == label)
        .collect()
}

// ═══════════════════════════════════════════════════════════════════════════
// Byte Pattern Generators
// ═══════════════════════════════════════════════════════════════════════════

/// Generate camera-like byte pattern.
///
/// Camera sensor images have:
/// - High byte-level noise (sensor thermal noise → high noise residual entropy)
/// - Variable block entropy (sky regions uniform, foliage regions complex)
/// - Correlated adjacent bytes (spatial coherence in natural scenes)
fn generate_camera_pattern(size: usize, seed: u8) -> Vec<u8> {
    let mut data = Vec::with_capacity(size);
    let mut state = seed as u32;

    for i in 0..size {
        // Simple LCG for deterministic randomness
        state = state.wrapping_mul(1103515245).wrapping_add(12345);
        let noise = ((state >> 16) & 0xFF) as u8;

        // Create spatial coherence: nearby bytes are correlated
        let base = if i < size / 3 {
            // "Sky region" — low entropy, smooth
            128u8.wrapping_add(noise / 16)
        } else if i < 2 * size / 3 {
            // "Foliage region" — high entropy, complex
            noise
        } else {
            // "Ground region" — medium entropy
            64u8.wrapping_add(noise / 4)
        };

        // Add sensor noise (high-frequency variation = high noise residual)
        let sensor_noise = ((state >> 8) & 0x1F) as u8;
        data.push(base.wrapping_add(sensor_noise));
    }
    data
}

/// Generate diffusion-model-like byte pattern.
///
/// Diffusion model outputs have:
/// - Smoother gradients (denoising removes high-frequency noise)
/// - More uniform block entropy (consistent detail level across regions)
/// - Less correlated channels (each channel generated somewhat independently)
fn generate_diffusion_pattern(size: usize, seed: u8) -> Vec<u8> {
    let mut data = Vec::with_capacity(size);
    let mut state = seed as u32;

    for i in 0..size {
        state = state.wrapping_mul(1103515245).wrapping_add(12345);

        // Smoother: use more bits of state for a wider but smoother distribution
        let smooth = ((state >> 10) % 200 + 28) as u8;

        // Add very mild variation (diffusion denoiser suppresses high-freq)
        let mild_noise = ((state >> 20) & 0x07) as u8;

        // Create uniform blocks (consistent detail level)
        let block = (i / 64) as u8;
        let base = smooth.wrapping_add(block.wrapping_mul(3));

        data.push(base.wrapping_add(mild_noise));
    }
    data
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_all_samples_count() {
        assert_eq!(all_samples().len(), 24);
    }

    #[test]
    fn test_human_samples_count() {
        assert_eq!(human_text_samples().len(), 10);
        assert!(human_text_samples()
            .iter()
            .all(|s| s.ground_truth == GroundTruth::Human));
    }

    #[test]
    fn test_ai_samples_count() {
        assert_eq!(ai_text_samples().len(), 10);
        assert!(ai_text_samples()
            .iter()
            .all(|s| s.ground_truth == GroundTruth::Ai));
    }

    #[test]
    fn test_image_patterns_count() {
        assert_eq!(camera_image_patterns().len(), 2);
        assert_eq!(diffusion_image_patterns().len(), 2);
    }

    #[test]
    fn test_samples_for_industry() {
        let journalism = samples_for_industry("journalism");
        assert!(journalism.len() >= 4); // 2 human news + 2 AI news + camera photos

        let education = samples_for_industry("education");
        assert!(education.len() >= 4); // 2 human essays + 2 AI essays
    }

    #[test]
    fn test_camera_pattern_deterministic() {
        let p1 = generate_camera_pattern(1024, 42);
        let p2 = generate_camera_pattern(1024, 42);
        assert_eq!(p1, p2);
    }

    #[test]
    fn test_diffusion_pattern_deterministic() {
        let p1 = generate_diffusion_pattern(1024, 42);
        let p2 = generate_diffusion_pattern(1024, 42);
        assert_eq!(p1, p2);
    }

    #[test]
    fn test_patterns_differ_by_seed() {
        let p1 = generate_camera_pattern(1024, 42);
        let p2 = generate_camera_pattern(1024, 99);
        assert_ne!(p1, p2);
    }
}
